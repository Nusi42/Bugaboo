//! Which master keys a backup may need (SEC-20, ADR-0046, amendment "backups are encrypted"): the
//! one that wrapped the key of an encrypted backup, and those that wrapped the stored secrets in
//! the copy of the database of any backup, encrypted or not. Such a key is never dropped by itself,
//! because copies of the backup may lie where Bugaboo cannot look; only
//! [`Database::drop_master_key`] drops it, when a person asks for that.
//!
//! The file `keys-of-backups.list` beside the key files names them, one ID in a line. It holds no
//! key. The keys are written there before the first byte of the database is copied, so a program
//! that is killed at any moment keeps a key too many, never one too few. When the file is missing
//! (the keys were made by an older Bugaboo, or copied here with `bugaboo keys import`) or damaged,
//! nobody knows, and every key there is counts as one a backup needs; the next backup or rotation
//! writes the list again with all of them.
//!
//! Changes of the two files that could cross each other (a backup takes the newest key while a
//! rotation retires it, in two programs) hold the lock of `keys-of-backups.lock`.
//!
//! [`Database::drop_master_key`]: crate::Database::drop_master_key

use std::fs::{File, OpenOptions};

use super::{
    KeyRing, MasterKey, Path, PathBuf, TechnicalName, read_file, replace_file, replace_master,
    write_first,
};
use crate::error::{SecretProblem, StoreError};

/// The file that names the keys of backups, in the keys folder.
pub const KEYS_OF_BACKUPS_FILE: &str = "keys-of-backups.list";

/// The file whose lock a change of the keys holds.
const LOCK_FILE: &str = "keys-of-backups.lock";

/// The file that every backup holds a shared lock on from its start to its end: while one is held,
/// a rotation retires no key and no key is dropped.
const COPYING_FILE: &str = "keys-of-backups.copying";

/// Makes the empty list that belongs to a new master key, which has wrapped nothing yet. It is
/// made before the key: a start that is cut off between the two has a list too early, never a key
/// without one.
pub(super) fn begin(folder: &Path) -> Result<(), StoreError> {
    write_first(&folder.join(KEYS_OF_BACKUPS_FILE), "")
}

/// While it is held, no backup is being made and none starts ([`KeyRing::no_backup_running`]), in
/// the keys folder it was taken in; a drop refuses one of another folder.
#[derive(Debug)]
pub struct NoBackupRunning {
    _copying: File,
    /// The keys folder whose backups it holds off.
    folder: PathBuf,
}

impl KeyRing {
    fn list(&self) -> PathBuf {
        self.folder.join(KEYS_OF_BACKUPS_FILE)
    }

    /// The file `name` in the keys folder that a lock is taken on, made when it is not there.
    fn lock_file(&self, name: &str) -> Result<File, StoreError> {
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.folder.join(name))
            .map_err(StoreError::KeyFile)
    }

    /// The lock on the changes of the keys, held until the file is dropped.
    fn hold(&self) -> Result<File, StoreError> {
        let lock = self.lock_file(LOCK_FILE)?;
        lock.lock().map_err(StoreError::KeyFile)?;
        Ok(lock)
    }

    /// The shared lock a backup holds from its start to its end, until the file is dropped: a
    /// rotation in this program or another retires no key meanwhile, and no key is dropped, so
    /// every key the copy may hold a secret wrapped by is still there when the backup names them.
    pub(crate) fn copying(&self) -> Result<File, StoreError> {
        let file = self.lock_file(COPYING_FILE)?;
        file.lock_shared().map_err(StoreError::KeyFile)?;
        Ok(file)
    }

    /// The proof that no backup is being made ([`Self::copying`]), and that none starts while it
    /// is held: a backup that starts meanwhile waits for it. A key is dropped under it, so no
    /// backup copies secrets of the key between the check of the backups that need it and the
    /// drop.
    ///
    /// # Errors
    /// [`StoreError::BackupRunning`] while a backup is being made, and when the file fails.
    pub fn no_backup_running(&self) -> Result<NoBackupRunning, StoreError> {
        let file = self.lock_file(COPYING_FILE)?;
        match file.try_lock() {
            Ok(()) => Ok(NoBackupRunning {
                _copying: file,
                folder: self.folder.clone(),
            }),
            Err(std::fs::TryLockError::WouldBlock) => Err(StoreError::BackupRunning),
            Err(std::fs::TryLockError::Error(error)) => Err(StoreError::KeyFile(error)),
        }
    }

    /// Whether no backup is being made now ([`Self::copying`]).
    fn nobody_copies(&self) -> Result<bool, StoreError> {
        match self.no_backup_running() {
            Ok(_) => Ok(true),
            Err(StoreError::BackupRunning) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// The keys the list names, or `None` when there is no list or one that cannot be read as a
    /// list, not even as text (it is logged): then every key counts.
    fn listed(&self) -> Result<Option<Vec<TechnicalName>>, StoreError> {
        let read = match read_file(&self.list()) {
            Ok(Some(text)) => text
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(TechnicalName::new)
                .collect::<Result<Vec<_>, _>>()
                .ok(),
            Ok(None) => return Ok(None),
            Err(StoreError::Secret(SecretProblem::BadKeyFile)) => None,
            Err(other) => return Err(other),
        };
        if read.is_none() {
            tracing::warn!(
                file = KEYS_OF_BACKUPS_FILE,
                "the list of the keys of backups is damaged; every master key is kept"
            );
        }
        Ok(read)
    }

    /// The keys the list names, held: without a list, or with a damaged one, every key there is,
    /// and the list is written again with all of them. Called while the lock is held.
    fn listed_or_all(&self) -> Result<Vec<TechnicalName>, StoreError> {
        if let Some(listed) = self.listed()? {
            return Ok(listed);
        }
        let all = self.ids()?;
        self.write_list(&all)?;
        Ok(all)
    }

    /// The IDs of the keys in the key file that a backup needs, or may need, oldest first.
    ///
    /// # Errors
    /// Fails when a file of the keys cannot be read.
    pub fn kept_for_backups(&self) -> Result<Vec<TechnicalName>, StoreError> {
        let mut ids = self.ids()?;
        if let Some(listed) = self.listed()? {
            ids.retain(|id| listed.contains(id));
        }
        Ok(ids)
    }

    fn write_list(&self, ids: &[TechnicalName]) -> Result<(), StoreError> {
        let mut text = String::new();
        for id in ids {
            text.push_str(id.as_str());
            text.push('\n');
        }
        replace_file(&self.folder, KEYS_OF_BACKUPS_FILE, &text)
    }

    /// The newest master key, to wrap the key of a backup with, named in the list together with
    /// `in_use` (the keys that wrap the stored secrets the backup copies) and, when `since` is
    /// given, every key made after the key `since` (a rotation while the backup copied may have
    /// wrapped secrets of the copy with it), on the disk before this returns, so a rotation in this
    /// program or another keeps them from now on. A key that is not in the key file is not named.
    pub(crate) fn keep_for_backup(
        &self,
        in_use: &[TechnicalName],
        since: Option<&TechnicalName>,
    ) -> Result<MasterKey, StoreError> {
        let _held = self.hold()?;
        let newest = self.newest()?;
        let present = self.ids()?;
        let made_since = since.map_or(&[][..], |since| {
            present
                .iter()
                .position(|id| id == since)
                .map_or(&present[..], |at| &present[at + 1..])
        });
        let mut ids = self.listed_or_all()?;
        let before = ids.len();
        for id in in_use.iter().chain(made_since).chain([newest.id()]) {
            if present.contains(id) && !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        if ids.len() != before {
            self.write_list(&ids)?;
        }
        Ok(newest)
    }

    /// Runs `work`, which puts a backup wrapped by the key `id` in its place, while nobody can
    /// drop that key.
    ///
    /// # Errors
    /// [`StoreError::BackupKeyMissing`] when a person dropped the key since the backup began; the
    /// error of `work`.
    pub(crate) fn while_kept<T>(
        &self,
        id: &TechnicalName,
        work: impl FnOnce() -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let _held = self.hold()?;
        if self.get(id)?.is_none() {
            return Err(StoreError::BackupKeyMissing(id.clone()));
        }
        work()
    }

    /// Removes the keys that nothing uses any more and saves the file: never the newest, never one
    /// of `in_use` (they wrap stored secrets), never one a backup needs, and none at all while a
    /// backup is being made; then they stay until the next rotation.
    pub(crate) fn retire_unused(&self, in_use: &[TechnicalName]) -> Result<(), StoreError> {
        let _held = self.hold()?;
        if !self.nobody_copies()? {
            tracing::info!(
                "a backup is being created, or a key is being dropped: no master key is retired until the next rotation"
            );
            return Ok(());
        }
        let keys = self.current()?;
        let newest = self.newest()?;
        let of_backups = self.listed_or_all()?;
        let kept: Vec<MasterKey> = keys
            .iter()
            .filter(|key| {
                key.id() == newest.id()
                    || in_use.contains(key.id())
                    || of_backups.contains(key.id())
            })
            .cloned()
            .collect();
        self.keep_only(&keys, &kept)
    }

    /// Removes the key `id` from the key file, and then from the list: a person asked for it. The
    /// caller checked that it is neither the newest nor in use by a stored secret, and holds the
    /// proof that no backup is being made: its copy may hold secrets wrapped by the key, and the
    /// backup names it only after the copy.
    pub(crate) fn drop_old(
        &self,
        id: &TechnicalName,
        no_backup: &NoBackupRunning,
    ) -> Result<(), StoreError> {
        if no_backup.folder != self.folder {
            return Err(StoreError::KeyFile(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "the proof that no backup is being made is of another keys folder",
            )));
        }
        let _held = self.hold()?;
        let keys = self.current()?;
        if self.newest()?.id() == id {
            return Err(StoreError::Secret(SecretProblem::KeyInUse));
        }
        let kept: Vec<MasterKey> = keys.iter().filter(|key| key.id() != id).cloned().collect();
        self.keep_only(&keys, &kept)?;
        if let Some(mut listed) = self.listed()?
            && listed.contains(id)
        {
            listed.retain(|named| named != id);
            self.write_list(&listed)?;
        }
        Ok(())
    }

    fn keep_only(&self, keys: &[MasterKey], kept: &[MasterKey]) -> Result<(), StoreError> {
        if kept.len() != keys.len() {
            replace_master(&self.folder, kept)?;
            self.current()?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/keys_of_backups.rs"]
mod tests;
