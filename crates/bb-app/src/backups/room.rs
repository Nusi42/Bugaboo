//! The room a backup needs on the disks it writes to (OPS-07, ADR-0046 "Room before the copy"),
//! checked before it copies anything, by the rule of an upload ([`leaves_room`]): the work folder
//! in the data folder gets the copy of the database, and the copies of the stored files and their
//! previews when the store has them elsewhere; the folder of the backups gets the archive, about as
//! big as all of them. When both folders seem to be on one disk, it needs room for both on the
//! disk with less room of the two, in case they are not one disk after all.

use std::path::{Path, PathBuf};

use bb_core::files::{DISK_KEPT_FREE_BYTES, leaves_room};
use bb_core::message::{self, Message};

/// What the stored files take in a backup beyond the sizes the database keeps of them, as the
/// store of the files measures it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilesRoom {
    /// The bytes of the previews of the files.
    pub previews: u64,
    /// Whether the files lie on this computer, so a backup reads them where they are and copies
    /// none into its work folder.
    pub in_place: bool,
}

/// The bytes free on the disks of the two folders of a backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskRoom {
    /// On the disk of the work folder.
    pub work: u64,
    /// On the disk of the folder of the backups.
    pub folder: u64,
    /// Whether the two folders are on one disk (one device, one volume), so both need room there.
    pub one_disk: bool,
}

/// What a backup writes, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupSize {
    /// The copy of the database.
    pub database: u64,
    /// The stored files and their previews.
    pub files: u64,
    /// Whether the files are read where they lie ([`FilesRoom::in_place`]).
    pub in_place: bool,
}

impl BackupSize {
    /// What the work folder takes: the copy of the database, and the copies of the files when they
    /// are fetched.
    const fn in_work(&self) -> u64 {
        if self.in_place {
            self.database
        } else {
            self.database.saturating_add(self.files)
        }
    }

    /// What the archive takes: about the database and the files together.
    const fn archive(&self) -> u64 {
        self.database.saturating_add(self.files)
    }

    /// Why a backup of this size is refused on `disks`, with `work` its work folder and `folder`
    /// the folder of the backups; `None` when there is room.
    #[must_use]
    pub fn refusal(&self, disks: &DiskRoom, work: &Path, folder: &Path) -> Option<NoRoomForBackup> {
        let short = |free: u64, bytes: u64, at: &Path| {
            (!leaves_room(free, bytes)).then(|| NoRoomForBackup {
                needed: bytes.saturating_add(DISK_KEPT_FREE_BYTES),
                folder: at.to_path_buf(),
            })
        };
        if disks.one_disk {
            // The smaller of the two counts: the folders may still lie on two disks the check of
            // one disk cannot tell apart (a folder mounted into a drive, two shares of one server).
            let (free, at) = if disks.folder < disks.work {
                (disks.folder, folder)
            } else {
                (disks.work, work)
            };
            return short(free, self.in_work().saturating_add(self.archive()), at);
        }
        short(disks.work, self.in_work(), work)
            .or_else(|| short(disks.folder, self.archive(), folder))
    }
}

/// A backup refused before it wrote anything, because the disk of `folder` has no room for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoRoomForBackup {
    /// How many bytes must be free there, the room that is always kept free included.
    pub needed: u64,
    /// The folder.
    pub folder: PathBuf,
}

impl NoRoomForBackup {
    /// What a person is told: wherever the backup was asked for, the same words.
    #[must_use]
    pub fn message(&self) -> Message {
        message::backups_no_room(message::BackupsNoRoom {
            folder: &self.folder.display(),
            size: &self.needed,
        })
    }
}

impl std::fmt::Display for NoRoomForBackup {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message().render())
    }
}

impl std::error::Error for NoRoomForBackup {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ops_07_on_one_disk_the_smaller_room_of_the_two_folders_counts() {
        let size = BackupSize {
            database: 1_000,
            files: 0,
            in_place: true,
        };
        let disks = DiskRoom {
            work: u64::MAX,
            folder: DISK_KEPT_FREE_BYTES,
            one_disk: true,
        };
        let refused = size.refusal(&disks, Path::new("work"), Path::new("folder"));
        assert_eq!(
            refused,
            Some(NoRoomForBackup {
                needed: 2_000 + DISK_KEPT_FREE_BYTES,
                folder: PathBuf::from("folder"),
            })
        );
    }
}
