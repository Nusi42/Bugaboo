//! The backup files of an installation, as the use cases see them ([`BackupFiles`]): created into
//! a folder of the installation while people work, listed, deleted, and cleared of what a backup
//! that never finished left behind. The server and the developer tool that makes the sample
//! organization (`bb-sample`) both use this one adapter; only the choice of the folder is theirs.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bb_app::agent_work::Pause;
use bb_app::backups::{BackupFile, BackupFiles, BackupFolder, KeepLease};
use bb_app::ports::BoxFuture;
use bb_core::backup::form::BackupForm;
use bb_core::backup::name::Purpose;
use bb_core::backup::run::CreatedFile;
use jiff::Timestamp;

use super::work::blocking;
use super::{BackupPlaces, backups_in, io, remove_leftovers};
use crate::db::Database;
use crate::error::StoreError;

/// The folder a backup goes into: the folder the setting `backups.folder` names (`Some`), or the
/// backups folder of the data folder (`None`). The caller decides whether a named folder may be
/// used (the server refuses one that others can open).
pub type FolderOf = Arc<dyn Fn(Option<&str>) -> std::io::Result<PathBuf> + Send + Sync>;

/// Whether the system says that a folder lies on a share of another computer (a mapped network
/// drive, a mounted share); the caller knows its system, so it answers.
pub type Elsewhere = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// Writes into the file of the data folder whether backups are encrypted, unless it says so
/// already; the data folder knows how to keep a file private.
pub type WriteForm = Arc<dyn Fn(BackupForm) -> std::io::Result<()> + Send + Sync>;

/// The backup files of one installation.
pub struct FolderBackups {
    database: Database,
    /// Where everything but the folder of the backups is; the folder comes from `folder_of`, and
    /// the form from whoever asks for a backup. Its `folder` is the backups folder of the data
    /// folder, where a backup works and what [`BackupFiles::remove_leftovers`] clears first.
    places: BackupPlaces,
    folder_of: FolderOf,
    write_form: WriteForm,
    /// `None`: the adapter cannot tell, so no folder is taken for one on another computer.
    elsewhere: Option<Elsewhere>,
}

impl FolderBackups {
    /// The backups of the installation whose database and data folder `places` name.
    #[must_use]
    pub fn new(
        database: Database,
        places: BackupPlaces,
        folder_of: FolderOf,
        write_form: WriteForm,
    ) -> Self {
        Self {
            database,
            places,
            folder_of,
            write_form,
            elsewhere: None,
        }
    }

    /// The same backups, with the judgment of whether a folder lies on another computer.
    #[must_use]
    pub fn judging_elsewhere(self, elsewhere: Elsewhere) -> Self {
        Self {
            elsewhere: Some(elsewhere),
            ..self
        }
    }

    /// The folder of the backups; the system is asked on a blocking thread (whether a named folder
    /// lies on another computer can take a while).
    async fn folder(&self, named: Option<String>) -> std::io::Result<PathBuf> {
        let folder_of = Arc::clone(&self.folder_of);
        on_disk(move || folder_of(named.as_deref())).await
    }
}

/// Every backup of an installation with its file, newest first: those in `of_the_settings`, the
/// folder new backups go into, and those in `of_the_data_folder`, its backups folder, each file
/// once when the two are one folder. A folder that is not there holds none. Blocking.
///
/// # Errors
/// Fails when one of the folders cannot be read.
pub fn backups_of(
    of_the_settings: &Path,
    of_the_data_folder: &Path,
) -> Result<Vec<(BackupFile, PathBuf)>, StoreError> {
    let mut folders = Vec::new();
    for (folder, path) in [
        (BackupFolder::OfTheSettings, of_the_settings),
        (BackupFolder::OfTheDataFolder, of_the_data_folder),
    ] {
        let found = match path.canonicalize() {
            Ok(found) => found,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(io(error)),
        };
        if !folders.iter().any(|(_, _, seen)| *seen == found) {
            folders.push((folder, path, found));
        }
    }
    let mut found = Vec::new();
    for (folder, path, _) in folders {
        let files = backups_in(path)?.into_iter();
        found.extend(files.map(|(name, path, size)| (BackupFile { name, size, folder }, path)));
    }
    found.sort_by_key(|(file, _)| std::cmp::Reverse(file.name.moment));
    Ok(found)
}

/// Runs file work on a blocking thread of the runtime ([`blocking`]), with the errors of the port.
async fn on_disk<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> std::io::Result<T> {
    blocking(move || work().map_err(io))
        .await
        .map_err(|error| plain(&error))
}

/// How time passes for the work of the server: the timer of its runtime (a backup that keeps the
/// lease of its job, *Wait for work*).
pub struct RuntimePause;

impl Pause for RuntimePause {
    fn pause(&self, length: std::time::Duration) -> BoxFuture<'static, ()> {
        Box::pin(tokio::time::sleep(length))
    }
}

/// The error of the port: a backup refused for want of room keeps its reason, so the use case
/// tells it in the same words as the command line.
fn plain(error: &StoreError) -> std::io::Error {
    match error {
        StoreError::BackupNoRoom(no_room) => {
            std::io::Error::new(std::io::ErrorKind::StorageFull, no_room.clone())
        }
        other => std::io::Error::other(other.to_string()),
    }
}

impl BackupFiles for FolderBackups {
    fn on_another_computer(&self, folder: &str) -> bool {
        self.elsewhere
            .as_ref()
            .is_some_and(|elsewhere| elsewhere(folder))
    }

    fn create<'a>(
        &'a self,
        folder: Option<String>,
        form: BackupForm,
        purpose: Purpose,
        now: Timestamp,
        keep: Option<KeepLease<'a>>,
    ) -> BoxFuture<'a, std::io::Result<CreatedFile>> {
        Box::pin(async move {
            let places = BackupPlaces {
                folder: self.folder(folder).await?,
                ..self.places.clone()
            };
            // Boxed: the backup holds the state of the copy across many awaits.
            let made = Box::pin(self.database.create_backup(&places, form, purpose, now));
            let made = match keep {
                // Stopped (dropped, and with it its work folder) when another worker holds the
                // job now.
                Some(keep) => keep.while_kept(made, &RuntimePause).await.ok_or_else(|| {
                    std::io::Error::other("another worker holds the job of the backup now")
                })?,
                None => made.await,
            };
            made.map(|created| created.file)
                .map_err(|error| plain(&error))
        })
    }

    fn remember_form(&self, form: BackupForm) -> BoxFuture<'_, std::io::Result<()>> {
        let write_form = Arc::clone(&self.write_form);
        Box::pin(on_disk(move || write_form(form)))
    }

    fn list(&self, folder: Option<String>) -> BoxFuture<'_, std::io::Result<Vec<BackupFile>>> {
        Box::pin(async move {
            let of_the_settings = self.folder(folder).await?;
            let of_the_data_folder = self.folder(None).await?;
            let found = on_disk(move || {
                backups_of(&of_the_settings, &of_the_data_folder).map_err(|error| plain(&error))
            })
            .await?;
            Ok(found.into_iter().map(|(file, _)| file).collect())
        })
    }

    fn delete(
        &self,
        folder: Option<String>,
        file: BackupFile,
    ) -> BoxFuture<'_, std::io::Result<()>> {
        Box::pin(async move {
            let folder = match file.folder {
                BackupFolder::OfTheSettings => self.folder(folder).await?,
                BackupFolder::OfTheDataFolder => self.folder(None).await?,
            };
            let path = folder.join(file.name.to_string());
            on_disk(move || std::fs::remove_file(path)).await
        })
    }

    fn remove_leftovers(&self, folder: Option<String>) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            match self.folder(folder).await {
                Ok(folder) => {
                    let removed = on_disk(move || {
                        remove_leftovers(&folder);
                        Ok(())
                    })
                    .await;
                    if let Err(error) = removed {
                        tracing::warn!(cause = %error, "what a backup left behind stays");
                    }
                }
                Err(error) => tracing::warn!(cause = %error, "the backups folder is not there"),
            }
        })
    }
}
