//! The commands of the file storage (ATT-06, ADR-0052 decisions 10 to 12): the move of the files to
//! S3-compatible storage and back, which checks every copy and goes on where it stopped; the mark
//! the start trusts; and backups that hold the files of S3-compatible storage. The storage is the
//! fake server of `bb-testing`, in memory.

use std::path::{Path, PathBuf};

use bb_app::files::FileStore as _;
use bb_core::files::{LinkTarget, MediaType, PreviewStatus, StoredFile};
use bb_core::id::UploadId;
use bb_core::security_log::Digest;
use bb_testing::s3::{BUCKET, FakeS3};
use bb_testing::{Failure, TestResult};
use jiff::Timestamp;

use super::*;
use crate::file_storage::{check_mark, read_mark};

/// An installation whose settings file names S3-compatible storage (the fake server), with the
/// secret of its key stored: the arguments of its commands, its data folder and its settings
/// file.
pub(crate) async fn installation_in_s3(
    root: &Path,
    fake: &FakeS3,
) -> Result<(StoreArgs, DataFolder), Failure> {
    let (_, data) = crate::cli::secrets::tests::installation(root).await?;
    let config = root.join("bugaboo.toml");
    std::fs::write(
        &config,
        format!(
            "port = 47201\ndata_dir = '{}'\nfiles_store = 's3'\nfiles_s3_address = '{}'\n\
             files_s3_bucket = '{BUCKET}'\nfiles_s3_region = 'eu-central-1'\n\
             files_s3_prefix = 'bugaboo'\nfiles_s3_key_id = 'made-up-key'\n",
            data.root().display(),
            fake.address(),
        ),
    )?;
    let args = StoreArgs {
        config: Some(config),
        ..StoreArgs::default()
    };
    let (_, store) = open(&args, "files secret", None).await?;
    store
        .database
        .put_secret(
            &store.keys,
            &secret_name()?,
            b"made-up-secret",
            Timestamp::now(),
        )
        .await?;
    Ok((args, data))
}

/// Stores `bytes` in `files` through an upload and records the stored file in the database.
pub(crate) async fn add_file(
    files: &StoredFiles,
    store: &Store,
    bytes: &[u8],
) -> Result<Digest, Failure> {
    let upload = UploadId::generate(&mut bb_app::context::SystemIds)?;
    files.begin_upload(upload).await?;
    files
        .write_part(upload, 0, bytes.to_vec())
        .await
        .map_err(|error| format!("{error:?}"))?;
    let inspected = files.inspect_upload(upload).await?;
    files.keep_upload(upload, inspected.hash).await?;
    store
        .database
        .put_stored_file(&StoredFile {
            hash: inspected.hash,
            size: i64::try_from(inspected.size)?,
            media_type: MediaType::unknown(),
            preview: PreviewStatus::Without,
            created_at: Timestamp::now(),
        })
        .await?;
    Ok(inspected.hash)
}

pub(crate) async fn read(files: &StoredFiles, hash: Digest) -> Result<Option<Vec<u8>>, Failure> {
    let Some(mut body) = files.open(hash, LinkTarget::File).await? else {
        return Ok(None);
    };
    let mut all = Vec::new();
    while let Some(piece) = body.reader.next_chunk().await? {
        all.extend(piece);
    }
    Ok(Some(all))
}

/// The settings, the database and the store of an installation.
pub(crate) async fn opened(args: &StoreArgs) -> Result<(crate::config::Settings, Store), Failure> {
    Ok(open(args, "files move", None).await?)
}

fn move_to(args: &StoreArgs, to: FileStoreKind) -> MoveArgs {
    MoveArgs {
        store: args.clone(),
        to,
    }
}

pub(crate) fn objects_in(fake: &FakeS3) -> Vec<String> {
    fake.keys()
        .into_iter()
        .filter(|key| key.starts_with("bugaboo/content/"))
        .collect()
}

#[tokio::test]
async fn att_06_files_move_copies_and_checks_every_file_and_starts_again_where_it_stopped()
-> TestResult {
    let folder = tempfile::tempdir()?;
    let fake = FakeS3::start().await?;
    let (args, data) = installation_in_s3(folder.path(), &fake).await?;
    let (settings, store) = opened(&args).await?;
    let disk = open_kind(FileStoreKind::ThisComputer, &settings, &data, &store).await?;
    let mut hashes = Vec::new();
    for number in 0..4 {
        hashes.push(add_file(&disk, &store, format!("file number {number}").as_bytes()).await?);
    }

    // The storage stops taking files after two: the move stops, says how far it came, and the
    // files stay where they were.
    fake.refuse_writes_after(2);
    let error = move_files(&move_to(&args, FileStoreKind::S3))
        .await
        .err()
        .ok_or("the move went on past a store that refused")?;
    assert!(format!("{error:#}").contains("after 2 of 4"), "{error:#}");
    assert_eq!(read_mark(&data), "this-computer");
    assert_eq!(objects_in(&fake).len(), 2);

    // Started again, it skips what is there and copies the rest.
    fake.take_writes();
    move_files(&move_to(&args, FileStoreKind::S3)).await?;
    let s3 = open_kind(FileStoreKind::S3, &settings, &data, &store).await?;
    assert_eq!(read_mark(&data), s3.place().mark());
    assert_eq!(objects_in(&fake).len(), 4);
    for (number, hash) in hashes.iter().enumerate() {
        let expected = format!("file number {number}").into_bytes();
        assert_eq!(read(&s3, *hash).await?, Some(expected.clone()));
        // Nothing is deleted from the old store.
        assert_eq!(read(&disk, *hash).await?, Some(expected));
    }
    // Once more is nothing to do.
    move_files(&move_to(&args, FileStoreKind::S3)).await?;

    // Back to this computer, where one file was lost meanwhile and another changed in the
    // storage: the changed one stops the move, which goes on once it is put right.
    let lost = hashes[0];
    let changed = hashes[1];
    disk.delete(lost).await?;
    let changed_key = format!(
        "bugaboo/content/{}/{}",
        &bb_core::hex::encode(changed.as_bytes())[..2],
        bb_core::hex::encode(changed.as_bytes())
    );
    let right = fake.object(&changed_key).ok_or("the object is there")?;
    fake.replace(&changed_key, b"other bytes");
    disk.delete(changed).await?;
    let config = args.config.clone().ok_or("a settings file")?;
    let text = std::fs::read_to_string(&config)?
        .replace("files_store = 's3'", "files_store = 'this-computer'");
    std::fs::write(&config, text)?;
    let error = move_files(&move_to(&args, FileStoreKind::ThisComputer))
        .await
        .err()
        .ok_or("a file with other bytes was moved")?;
    assert!(format!("{error:#}").contains("other bytes"), "{error:#}");
    assert!(read(&disk, changed).await?.is_none(), "not copied");
    fake.replace(&changed_key, &right);
    move_files(&move_to(&args, FileStoreKind::ThisComputer)).await?;
    assert_eq!(read_mark(&data), "this-computer");
    assert_eq!(read(&disk, changed).await?, Some(right));
    assert!(
        read(&disk, lost).await?.is_some(),
        "copied back from the storage"
    );
    Ok(())
}

#[tokio::test]
async fn att_06_files_move_refuses_a_running_server_and_a_store_the_settings_do_not_name()
-> TestResult {
    let folder = tempfile::tempdir()?;
    let fake = FakeS3::start().await?;
    let (args, data) = installation_in_s3(folder.path(), &fake).await?;
    let error = move_files(&move_to(&args, FileStoreKind::ThisComputer))
        .await
        .err()
        .ok_or("moved to a store the settings do not name")?;
    assert!(format!("{error:#}").contains("files_store"), "{error:#}");
    let running = data.lock_server()?.ok_or("the folder was locked already")?;
    let error = move_files(&move_to(&args, FileStoreKind::S3))
        .await
        .err()
        .ok_or("moved beside a running server")?;
    assert!(format!("{error:#}").contains("Stop it"), "{error:#}");
    drop(running);
    Ok(())
}

#[tokio::test]
async fn att_06_the_server_does_not_start_on_a_store_that_does_not_hold_the_files() -> TestResult {
    let folder = tempfile::tempdir()?;
    let fake = FakeS3::start().await?;
    let (args, data) = installation_in_s3(folder.path(), &fake).await?;
    let (settings, store) = opened(&args).await?;
    let s3 = open_kind(FileStoreKind::S3, &settings, &data, &store).await?;
    // No file yet: the storage the settings name is taken at once.
    check_mark(&s3, &data, &store.database).await?;
    assert_eq!(read_mark(&data), s3.place().mark());
    // A file in it; the settings then name this computer, which does not have it.
    add_file(&s3, &store, b"kept in the storage").await?;
    let disk = open_kind(FileStoreKind::ThisComputer, &settings, &data, &store).await?;
    let error = check_mark(&disk, &data, &store.database)
        .await
        .err()
        .ok_or("started on a store without the files")?;
    assert!(
        format!("{error:#}").contains("bugaboo files move --to this-computer"),
        "{error:#}"
    );
    Ok(())
}

#[tokio::test]
async fn att_06_the_secret_of_the_store_is_stored_encrypted_and_never_answered() -> TestResult {
    let folder = tempfile::tempdir()?;
    let fake = FakeS3::start().await?;
    let (args, data) = installation_in_s3(folder.path(), &fake).await?;
    let (_, store) = opened(&args).await?;
    // The value in the database is not the secret, and the store opens with the one stored.
    let names = store.database.secret_names().await?;
    assert!(names.contains(&secret_name()?));
    let database_file: PathBuf = data.database_file();
    let raw = std::fs::read(&database_file)?;
    assert!(
        !raw.windows(b"made-up-secret".len())
            .any(|window| window == b"made-up-secret"),
        "the secret is not in the database as it is"
    );
    let (settings, _) = opened(&args).await?;
    assert!(!format!("{settings:?}").contains("made-up-secret"));
    let s3 = open_kind(FileStoreKind::S3, &settings, &data, &store).await?;
    s3.check().await?;
    assert!(fake.every_request_signed());
    Ok(())
}
