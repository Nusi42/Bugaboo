//! The backup files of an installation, as the use cases see them ([`BackupFiles`]): created into
//! a folder of the installation while people work, listed, deleted, and cleared of what a backup
//! that never finished left behind. The server and the developer tool that makes the sample
//! organization (`bb-sample`) both use this one adapter; only the choice of the folder is theirs.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bb_app::agent_work::Pause;
use bb_app::backups::{BackupFile, BackupFiles, BackupFolder, KeepLease};
use bb_app::ports::BoxFuture;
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

/// The backup files of one installation.
pub struct FolderBackups {
    database: Database,
    /// Where everything but the folder of the backups is; the folder comes from `folder_of`.
    places: BackupPlaces,
    folder_of: FolderOf,
    /// `None`: the adapter cannot tell, so no folder is taken for one on another computer.
    elsewhere: Option<Elsewhere>,
}

impl FolderBackups {
    /// The backups of the installation whose database and data folder `places` name.
    #[must_use]
    pub fn new(database: Database, places: BackupPlaces, folder_of: FolderOf) -> Self {
        Self {
            database,
            places,
            folder_of,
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
/// once when the two are one folder. Blocking.
///
/// # Errors
/// Fails when one of the folders cannot be read.
pub fn backups_of(
    of_the_settings: &Path,
    of_the_data_folder: &Path,
) -> Result<Vec<(BackupFile, PathBuf)>, StoreError> {
    let mut folders = vec![(BackupFolder::OfTheSettings, of_the_settings)];
    if of_the_settings.canonicalize().map_err(io)?
        != of_the_data_folder.canonicalize().map_err(io)?
    {
        folders.push((BackupFolder::OfTheDataFolder, of_the_data_folder));
    }
    let mut found = Vec::new();
    for (folder, path) in folders {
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

fn plain(error: &StoreError) -> std::io::Error {
    std::io::Error::other(error.to_string())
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
            let made = Box::pin(self.database.create_backup(&places, purpose, now));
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
