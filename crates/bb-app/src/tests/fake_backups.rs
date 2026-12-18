//! The backups part of the in-memory store (OPS-07), and backup files kept in memory.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use bb_core::backup::form::BackupForm;
use bb_core::backup::name::{BackupName, Purpose};
use bb_core::backup::run::{BackupRun, CreatedFile};
use bb_core::security_log::Digest;
use bb_core::technical::TechnicalName;
use bb_core::version::Version;
use jiff::Timestamp;

use super::fake::{FakeError, FakeStore, Tx};
use crate::backups::{
    BackupFile, BackupFiles, BackupFolder, BackupStore, KeepLease, NoRoomForBackup,
};
use crate::ports::BoxFuture;

impl BackupStore for FakeStore {
    async fn backup_runs(&self, limit: u64) -> Result<Vec<BackupRun>, FakeError> {
        Ok(self.read(|state| {
            let mut runs = state.backup_runs.clone();
            runs.sort_by_key(|run| std::cmp::Reverse(run.at));
            runs.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
            runs
        }))
    }

    async fn insert_backup_run(tx: &mut Tx, run: &BackupRun) -> Result<(), FakeError> {
        tx.state.backup_runs.push(run.clone());
        Ok(())
    }

    async fn lock_backup_asks(_tx: &mut Tx) -> Result<(), FakeError> {
        Ok(())
    }

    async fn newest_key_exported_at(&self) -> Result<Option<Timestamp>, FakeError> {
        // The newest key of the fake installation is `k1`.
        Ok(self.read(|state| state.key_exports.get("k1").copied()))
    }

    async fn backup_encryption_version(&self) -> Result<i64, FakeError> {
        Ok(self.read(|state| state.backup_encryption_version))
    }

    async fn put_key_export(
        tx: &mut Tx,
        key: &TechnicalName,
        at: Timestamp,
    ) -> Result<(), FakeError> {
        tx.state.key_exports.insert(key.as_str().to_owned(), at);
        Ok(())
    }

    async fn forget_key_export(tx: &mut Tx, key: &TechnicalName) -> Result<(), FakeError> {
        tx.state.key_exports.remove(key.as_str());
        Ok(())
    }

    async fn count_backup_encryption_up(tx: &mut Tx, version: Version) -> Result<bool, FakeError> {
        if tx.state.backup_encryption_version != version.get() {
            return Ok(false);
        }
        tx.state.backup_encryption_version += 1;
        Ok(true)
    }
}

/// How a folder on a mapped network drive of the fake begins: the system would say it lies on
/// another computer.
pub(crate) const A_SHARE_BEHIND_A_DRIVE: &str = "Z:\\";

/// Backup files kept in memory: a name and a size each.
#[derive(Default)]
pub(crate) struct MemoryBackups {
    pub(crate) files: Mutex<Vec<BackupFile>>,
    /// The folders whose leftovers were removed, in order.
    pub(crate) cleaned: Mutex<Vec<Option<String>>>,
    /// The form of each backup created, in order.
    pub(crate) forms: Mutex<Vec<BackupForm>>,
    /// What the file of the data folder says about the form of the backups.
    pub(crate) remembered: Mutex<Option<BackupForm>>,
    /// Whether a backup fails (the disk is full).
    pub(crate) broken: AtomicBool,
    /// The disk without room that a backup is refused for, if any.
    pub(crate) no_room: Mutex<Option<NoRoomForBackup>>,
}

impl BackupFiles for MemoryBackups {
    fn remember_form(&self, form: BackupForm) -> BoxFuture<'_, std::io::Result<()>> {
        Box::pin(async move {
            *self
                .remembered
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(form);
            Ok(())
        })
    }

    fn on_another_computer(&self, folder: &str) -> bool {
        folder.starts_with(A_SHARE_BEHIND_A_DRIVE)
    }

    fn create<'a>(
        &'a self,
        _folder: Option<String>,
        form: BackupForm,
        purpose: Purpose,
        now: Timestamp,
        _keep: Option<KeepLease<'a>>,
    ) -> BoxFuture<'a, std::io::Result<CreatedFile>> {
        if self.broken.load(Ordering::SeqCst) {
            return Box::pin(async { Err(std::io::Error::other("the disk is full")) });
        }
        let no_room = self
            .no_room
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        if let Some(no_room) = no_room {
            return Box::pin(async {
                Err(std::io::Error::new(
                    std::io::ErrorKind::StorageFull,
                    no_room,
                ))
            });
        }
        let name = BackupName::new(purpose, now, "0.6.0");
        let mut files = self
            .files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        self.forms
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(form);
        files.push(BackupFile {
            name: name.clone(),
            size: 100,
            folder: BackupFolder::OfTheSettings,
        });
        Box::pin(async move {
            Ok(CreatedFile {
                name,
                size: 100,
                checksum: Digest::new([7; 32]),
            })
        })
    }

    fn list(&self, _folder: Option<String>) -> BoxFuture<'_, std::io::Result<Vec<BackupFile>>> {
        let files = self
            .files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        Box::pin(async move { Ok(files) })
    }

    fn delete(
        &self,
        _folder: Option<String>,
        file: BackupFile,
    ) -> BoxFuture<'_, std::io::Result<()>> {
        self.files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .retain(|kept| *kept != file);
        Box::pin(async { Ok(()) })
    }

    fn remove_leftovers(&self, folder: Option<String>) -> BoxFuture<'_, ()> {
        self.cleaned
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(folder);
        Box::pin(async {})
    }
}
