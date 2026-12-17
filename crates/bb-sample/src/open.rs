//! Opening a data folder for the sample: the database (migrated to the newest schema), its keys
//! and the security log, and the use cases on it with the folders a server keeps its files in. A
//! new sample and an addition to one that exists open their folder the same way.

use std::path::Path;
use std::sync::Arc;

use bb_app::auth::{AuthServices, NoFailureLimit};
use bb_auth::{CsrfKey, PasswordHasher};
use bb_core::backup::form::BackupForm;
use bb_core::data_folder::{BACKUPS_FOLDER, PRIVACY_FOLDER, REPLAY_LIST_FILE};
use bb_core::message::{self, Message};
use bb_files::{DiskExports, EXPORTS_FOLDER, FILES_FOLDER, PreviewCommand, StoredFiles};
use bb_store::backup::{BackupPlaces, FolderBackups, FolderOf};
use bb_store::{
    AuthStorage, DATABASE_FILE, Database, KEYS_FOLDER, KeyRing, LOGS_FOLDER, LogSeal,
    SECURITY_LOG_ANCHOR_FILE,
};
use jiff::Timestamp;

use crate::clock::SampleClock;
use crate::error::{SampleError, Step};
use crate::generate::Target;

/// The database with what the use cases need around it.
pub(crate) struct Opened {
    pub(crate) database: Database,
    pub(crate) storage: AuthStorage,
    pub(crate) seal: LogSeal,
    keys: Arc<KeyRing>,
}

/// The use cases on the opened database, on the clock of the sample, with the folders of
/// `data_folder` a server keeps its files in.
pub(crate) fn services_on(
    opened: &Opened,
    clock: Arc<SampleClock>,
    data_folder: &Path,
) -> Result<AuthServices<AuthStorage>, SampleError> {
    let services = AuthServices::new(
        opened.storage.clone(),
        clock,
        PasswordHasher::new().map_err(|error| SampleError::step(Step::PasswordHasher, &error))?,
        // Passkeys come later (AUTH-08, PRIV-04 and the sample of M3 on).
        None,
        CsrfKey::from_bytes(opened.keys.csrf_key().to_bytes()),
        Arc::new(NoFailureLimit),
        Message::from(message::APP_NAME).render(),
    )
    // An address of its own under the domain of its people: the server that opens the sample
    // later is started with the address people reach it at.
    .with_public_url(format!("https://{}", crate::people_plan::EMAIL_DOMAIN));
    Ok(with_folders(
        services,
        data_folder,
        &opened.database,
        Arc::clone(&opened.keys),
    ))
}

/// The backups of the sample, in the backups folder of its data folder, as a server makes them.
fn backups(
    data_folder: &Path,
    database: &Database,
    keys: Arc<KeyRing>,
    files: Arc<StoredFiles>,
) -> FolderBackups {
    let folder = data_folder.join(BACKUPS_FOLDER);
    let places = BackupPlaces {
        folder: folder.clone(),
        files,
        replay_list: data_folder.join(PRIVACY_FOLDER).join(REPLAY_LIST_FILE),
        // Only a restore writes the replay list; the sample makes backups and restores none.
        write_replay_list: Arc::new(|path: &Path, bytes: &[u8]| {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(path, bytes)
        }),
        keys,
        // The setting says it for each backup.
        form: BackupForm::Encrypted,
    };
    let folder_of: FolderOf = Arc::new(move |_| Ok(folder.clone()));
    // The server that opens the sample writes the file for the backup before an upgrade itself.
    FolderBackups::new(database.clone(), places, folder_of, Arc::new(|_| Ok(())))
}

/// The services with the folders of `data_folder` a server keeps its files in.
fn with_folders(
    services: AuthServices<AuthStorage>,
    data_folder: &Path,
    database: &Database,
    keys: Arc<KeyRing>,
) -> AuthServices<AuthStorage> {
    // The files of the sample and their previews are made in this process: nobody attacks it, and
    // the program that would be the child is not this one.
    let files = Arc::new(StoredFiles::on_disk(
        data_folder.join(FILES_FOLDER),
        PreviewCommand::in_process(),
    ));
    services
        .with_files(Arc::clone(&files) as Arc<dyn bb_app::files::FileStore>)
        // The files of *Download my data* and the backups of part 8, where a server keeps them.
        .with_exports(Arc::new(DiskExports::new(data_folder.join(EXPORTS_FOLDER))))
        .with_backups(Arc::new(backups(data_folder, database, keys, files)))
}

/// Opens (and migrates) the database and the keys in `data_folder`.
pub(crate) async fn open(
    data_folder: &Path,
    target: &Target,
    applied_at: Timestamp,
) -> Result<Opened, SampleError> {
    let keys_folder = data_folder.join(KEYS_FOLDER);
    let logs_folder = data_folder.join(LOGS_FOLDER);
    let made = [
        data_folder.to_path_buf(),
        keys_folder.clone(),
        logs_folder.clone(),
        data_folder.join(EXPORTS_FOLDER),
        data_folder.join(BACKUPS_FOLDER),
    ];
    for folder in &made {
        std::fs::create_dir_all(folder).map_err(|error| SampleError::folder(folder, &error))?;
    }
    let database = match target {
        Target::BuiltIn => Database::connect_file(&data_folder.join(DATABASE_FILE)).await?,
        Target::Address(url) => Database::connect(url).await?,
    };
    database.migrate(applied_at).await?;
    let keys = Arc::new(database.open_keys(&keys_folder).await?);
    let seal = LogSeal::new(&keys, logs_folder.join(SECURITY_LOG_ANCHOR_FILE));
    let storage = AuthStorage::new(database.clone(), Arc::clone(&keys), seal.clone());
    Ok(Opened {
        database,
        storage,
        seal,
        keys,
    })
}
