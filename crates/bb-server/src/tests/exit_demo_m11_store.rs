//! The file storage of the exit demo of M11 (docs/milestones/M11/README.md, step 8): the files of
//! an installation, a file of the documents with its preview among them, are moved to
//! S3-compatible storage (the fake server of `bb-testing`) by `bugaboo files move`; afterwards each
//! one is read back from the storage as it was, the start trusts the storage, and a backup holds
//! them, so a restore puts a lost one back. The screens of step 8 are
//! `web/app/e2e/m11-exit-demo.spec.ts`, whose test server keeps its files on its own computer; that
//! the pages of a server on the storage open its files and previews without naming the storage is
//! `files_s3_http.rs`.

use bb_app::files::FileStore as _;
use bb_core::files::FileStoreKind;
use bb_dev_words::sample::Layout;
use bb_files::fixtures::{Format, picture, text_pdf};
use bb_store::backup::backups_in;
use bb_testing::TestResult;
use bb_testing::s3::FakeS3;

use super::super::files::open_kind;
use super::super::files::tests::{add_file, installation_in_s3, objects_in, opened, read};
use super::super::files::{FilesCommand, MoveArgs, files};
use super::*;
use crate::file_storage::{check_mark, read_mark};

#[tokio::test]
async fn m11_exit_demo_8_the_files_move_to_s3_compatible_storage_and_a_backup_holds_them()
-> TestResult {
    let documents = Layout::bundled()?.issues.work.documents;
    let folder = tempfile::tempdir()?;
    let fake = FakeS3::start().await?;
    let (args, data) = installation_in_s3(folder.path(), &fake).await?;
    let (settings, store) = opened(&args).await?;
    let disk = open_kind(FileStoreKind::ThisComputer, &settings, &data, &store).await?;
    // A file of the documents (the PDF of the sample's wireframes) and a preview picture, kept on
    // this computer as before the move.
    let lines: Vec<&str> = documents
        .files
        .first()
        .ok_or("the sample has files")?
        .lines
        .iter()
        .map(String::as_str)
        .collect();
    let contents = [text_pdf(&lines), picture(40, 30, Format::Png)];
    let mut hashes = Vec::new();
    for bytes in &contents {
        hashes.push(add_file(&disk, &store, bytes).await?);
    }
    drop(store);

    files(FilesCommand::Move(MoveArgs {
        store: args.clone(),
        to: FileStoreKind::S3,
    }))
    .await?;
    let (settings, store) = opened(&args).await?;
    let s3 = open_kind(FileStoreKind::S3, &settings, &data, &store).await?;
    assert_eq!(read_mark(&data), s3.place().mark());
    check_mark(&s3, &data, &store.database).await?;
    assert_eq!(objects_in(&fake).len(), contents.len());
    for (hash, bytes) in hashes.iter().zip(&contents) {
        assert_eq!(read(&s3, *hash).await?.as_ref(), Some(bytes));
    }
    drop(store);

    // A backup holds the files of the storage: one that is lost there comes back with a restore.
    backup(&BackupArgs {
        store: args.clone(),
        to: None,
        command: None,
    })
    .await?;
    let found = backups_in(&data.backups())?;
    let (_, archive, _) = found.last().ok_or("a backup")?;
    let lost = *hashes.first().ok_or("a file")?;
    s3.delete(lost).await?;
    assert!(read(&s3, lost).await?.is_none());
    restore(&RestoreArgs {
        store: args.clone(),
        file: archive.clone(),
        replay_list: None,
    })
    .await?;
    assert_eq!(read(&s3, lost).await?.as_ref(), contents.first());
    Ok(())
}
