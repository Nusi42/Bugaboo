//! The *File storage* of an installation (ATT-06, ADR-0052 decisions 10 to 12): the store the
//! start-up settings name, opened with the secret of its key, which is kept encrypted with the
//! master key (SEC-16) and never shown; and the mark that says which store holds every file.
//!
//! **The mark.** `files/store.mark` names the store that holds every file the database names, as
//! the last finished `bugaboo files move` left it (none: *This computer*). The server does not
//! start when the settings name another store and the database names a file, since that store
//! would not have it; a database without files takes the store the settings name.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::anyhow;
use bb_core::files::{FileStoreKind, S3_SECRET};
use bb_core::message;
use bb_core::technical::TechnicalName;
use bb_files::preview::ShutInSeen;
use bb_files::{PreviewCommand, S3Settings, StorePlace, StoredFiles};
use bb_store::{Database, KeyRing, SecretProblem, StoreError};
use zeroize::Zeroizing;

use crate::config::{ConfigError, S3Place, SettingName, Settings};
use crate::data_folder::{DataFolder, Existing, write_private};
use crate::wiring::{PREVIEW_COMMAND, database_failed};

/// The name of the mark in the files folder.
const MARK: &str = "store.mark";

/// The name of the stored secret.
pub(crate) fn secret_name() -> anyhow::Result<TechnicalName> {
    TechnicalName::new(S3_SECRET).map_err(|_| anyhow!("{S3_SECRET}"))
}

/// The secret of the key of S3-compatible storage. A missing one is explained with the command
/// that stores it.
pub(crate) async fn secret(
    database: &Database,
    keys: &KeyRing,
) -> anyhow::Result<Zeroizing<String>> {
    match database.get_secret(keys, &secret_name()?).await {
        Ok(bytes) => String::from_utf8(bytes.to_vec())
            .map(Zeroizing::new)
            .map_err(|_| anyhow!(message::files_secret_missing("bugaboo files secret").render())),
        Err(StoreError::Secret(SecretProblem::Missing)) => Err(anyhow!(
            message::files_secret_missing("bugaboo files secret").render()
        )),
        Err(error) => Err(database_failed(&error)),
    }
}

/// The settings of the library for the place the start-up settings name, with the secret.
pub(crate) fn s3_settings(place: &S3Place, secret: Zeroizing<String>) -> S3Settings {
    S3Settings {
        address: place.address.clone(),
        bucket: place.bucket.clone(),
        region: place.region.clone(),
        prefix: place.prefix.clone(),
        key_id: place.key_id.clone(),
        secret,
    }
}

/// The store of `kind`, with the uploads and the work of previews in the files folder of `data`;
/// S3-compatible storage with the place the settings give and the stored secret.
pub(crate) async fn open_file_store(
    kind: FileStoreKind,
    settings: &Settings,
    data: &DataFolder,
    database: &Database,
    keys: &KeyRing,
    previews: PreviewCommand,
) -> anyhow::Result<StoredFiles> {
    match (kind, &settings.s3) {
        (FileStoreKind::ThisComputer, _) => Ok(StoredFiles::on_disk(data.files(), previews)),
        (FileStoreKind::S3, None) => Err(anyhow!(
            ConfigError::FilesS3Missing(SettingName::FilesS3Address).message()
        )),
        (FileStoreKind::S3, Some(place)) => {
            let s3 = s3_settings(place, secret(database, keys).await?);
            StoredFiles::in_s3(data.files(), &s3, previews)
                .map_err(|error| anyhow!(message::files_store_unusable(error).render()))
        }
    }
}

/// The store the settings name, for a command that makes no previews (backups, restores, the move):
/// the preview command of this program all the same, so the store is the server's.
pub(crate) async fn open_files(
    settings: &Settings,
    data: &DataFolder,
    database: &Database,
    keys: &KeyRing,
) -> anyhow::Result<Arc<StoredFiles>> {
    let previews = PreviewCommand::of_this_program(PREVIEW_COMMAND)
        .map_err(|error| anyhow!(error.to_string()))?;
    open_file_store(
        settings.files_store,
        settings,
        data,
        database,
        keys,
        previews,
    )
    .await
    .map(Arc::new)
}

/// The store of the running server, with previews made by this program, and what the status page
/// learns of the child of a preview: the store the settings name, refused when it does not hold
/// the files yet (ADR-0052, decision 11).
pub(crate) async fn server_store(
    settings: &Settings,
    data: &DataFolder,
    database: &Database,
    keys: &KeyRing,
) -> anyhow::Result<(Arc<StoredFiles>, ShutInSeen)> {
    let previews = PreviewCommand::of_this_program(PREVIEW_COMMAND)
        .map_err(|error| anyhow!(error.to_string()))?;
    let shut_in = previews.shut_in_seen();
    let files = open_file_store(
        settings.files_store,
        settings,
        data,
        database,
        keys,
        previews,
    )
    .await?;
    check_mark(&files, data, database).await?;
    Ok((Arc::new(files), shut_in))
}

fn mark_path(data: &DataFolder) -> PathBuf {
    data.files().join(MARK)
}

/// The mark of the store that holds every file: *This computer* when there is none.
pub(crate) fn read_mark(data: &DataFolder) -> String {
    std::fs::read_to_string(mark_path(data)).map_or_else(
        |_| FileStoreKind::ThisComputer.code().to_owned(),
        |text| text.trim().to_owned(),
    )
}

/// Writes the mark of `place`.
pub(crate) fn write_mark(data: &DataFolder, place: &StorePlace) -> anyhow::Result<()> {
    std::fs::create_dir_all(data.files())?;
    write_private(&mark_path(data), place.mark().as_bytes(), Existing::Replace)?;
    Ok(())
}

/// Refuses a store that does not hold every file the database names, as far as the mark tells;
/// a database without files takes the store at once (ADR-0052, decision 11).
pub(crate) async fn check_mark(
    files: &StoredFiles,
    data: &DataFolder,
    database: &Database,
) -> anyhow::Result<()> {
    let place = files.place();
    let marked = read_mark(data);
    if marked == place.mark() {
        return Ok(());
    }
    let named = database
        .stored_file_hashes()
        .await
        .map_err(|error| database_failed(&error))?;
    if named.is_empty() {
        return write_mark(data, &place);
    }
    Err(anyhow!(
        message::files_store_not_moved(message::FilesStoreNotMoved {
            command: &format!("bugaboo files move --to {}", kind_of(&place).code()),
            marked: &marked,
        })
        .render()
    ))
}

/// The kind of a place, as `files_store` names it.
pub(crate) fn kind_of(place: &StorePlace) -> FileStoreKind {
    match place {
        StorePlace::ThisComputer => FileStoreKind::ThisComputer,
        StorePlace::S3 { .. } => FileStoreKind::S3,
    }
}
