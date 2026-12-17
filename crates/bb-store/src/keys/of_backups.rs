//! Which master keys ever wrapped the key of an encrypted backup (SEC-20, ADR-0046, amendment
//! "backups are encrypted"). Such a key is never dropped by itself, because copies of the backup
//! may lie where Bugaboo cannot look; only [`Database::drop_master_key`] drops it, when a person
//! asks for that.
//!
//! The file `keys-of-backups.list` beside the key files names them, one ID in a line. It holds no
//! key. A key is written there before the first byte of a backup is, so a program that is killed
//! at any moment keeps a key too many, never one too few. When the file is missing (the keys were
//! made by an older Bugaboo, or copied here with `bugaboo keys import`), nobody knows, and every
//! key there is counts as one that wrapped a backup.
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

/// Makes the empty list that belongs to a new master key, which has wrapped nothing yet. It is
/// made before the key: a start that is cut off between the two has a list too early, never a key
/// without one.
pub(super) fn begin(folder: &Path) -> Result<(), StoreError> {
    write_first(&folder.join(KEYS_OF_BACKUPS_FILE), "")
}

impl KeyRing {
    fn list(&self) -> PathBuf {
        self.folder.join(KEYS_OF_BACKUPS_FILE)
    }

    /// The lock on the changes of the keys, held until the file is dropped.
    fn hold(&self) -> Result<File, StoreError> {
        let lock = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.folder.join(LOCK_FILE))
            .map_err(StoreError::KeyFile)?;
        lock.lock().map_err(StoreError::KeyFile)?;
        Ok(lock)
    }

    /// The keys the list names, or `None` when there is no list.
    fn listed(&self) -> Result<Option<Vec<TechnicalName>>, StoreError> {
        let Some(text) = read_file(&self.list())? else {
            return Ok(None);
        };
        text.lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|id| {
                TechnicalName::new(id).map_err(|_| StoreError::Secret(SecretProblem::BadKeyFile))
            })
            .collect::<Result<_, _>>()
            .map(Some)
    }

    /// The IDs of the keys in the key file that wrapped a backup, or may have, oldest first.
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

    /// The newest master key, to wrap the key of a backup with. The list names it, on the disk,
    /// before this returns, so a rotation in this program or another keeps it from now on.
    pub(crate) fn key_for_backup(&self) -> Result<MasterKey, StoreError> {
        let _held = self.hold()?;
        let newest = self.newest()?;
        let listed = self.listed()?;
        let named = listed
            .as_ref()
            .is_some_and(|listed| listed.contains(newest.id()));
        if !named {
            // Without a list, every key there is may have wrapped a backup: they are all named.
            let mut ids = match listed {
                Some(listed) => listed,
                None => self.ids()?,
            };
            if !ids.contains(newest.id()) {
                ids.push(newest.id().clone());
            }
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
    /// of `in_use` (they wrap stored secrets), never one that wrapped a backup.
    pub(crate) fn retire_unused(&self, in_use: &[TechnicalName]) -> Result<(), StoreError> {
        let _held = self.hold()?;
        let keys = self.current()?;
        let newest = self.newest()?;
        let of_backups = self.kept_for_backups()?;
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
    /// caller checked that it is neither the newest nor in use by a stored secret.
    pub(crate) fn drop_old(&self, id: &TechnicalName) -> Result<(), StoreError> {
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
