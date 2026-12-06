//! *Lock for editing* of a file (DOC-07, ADR-0051, decision 10; ADR-0019, amendment 2026-12-04): a
//! record of its own, not an edit lock of long text. It names its holder and since when, has no
//! heartbeat because the work happens outside Bugaboo, and ends at [`FILE_LOCK_DAYS`] at the
//! latest.

use jiff::Timestamp;

use crate::id::{DocumentId, UserId};
use crate::personal::Entity;

/// The most days a file lock holds: after them a daily job ends it and tells its holder
/// (ADR-0051, decision 10).
pub const FILE_LOCK_DAYS: i64 = 7;

words! {
    /// What a holder of a file lock is told (DOC-07).
    pub enum FileLockNote {
        /// The lock ended by itself after [`FILE_LOCK_DAYS`].
        Ended => "ended",
        /// Somebody with *Delete documents* unlocked it.
        Unlocked => "unlocked",
        /// Somebody asks the holder to finish (*Ask … to finish*).
        FinishAsked => "finish-asked",
    }
}

words_in_api!(
    FileLockNote,
    "What the holder of a lock for editing of a file is told: it ended after its days, somebody unlocked it, or somebody asks them to finish."
);

/// The lock of one file: at most one for each file (ADR-0051, decision 10).
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct FileLock {
    /// The file that is locked.
    #[not_personal]
    pub document: DocumentId,
    /// Who holds the lock: only they upload, rename, move or delete the file while it holds.
    #[personal(category = "activity", basis = "contract")]
    #[person(holder)]
    pub holder: UserId,
    /// Since when; others see it, and the lock ends [`FILE_LOCK_DAYS`] after it.
    #[personal(category = "activity", basis = "contract")]
    pub since: Timestamp,
}

impl FileLock {
    /// How long a lock holds at most: [`FILE_LOCK_DAYS`].
    fn lasts() -> jiff::SignedDuration {
        crate::time::days(FILE_LOCK_DAYS)
    }

    /// The moment the lock ends by itself.
    #[must_use]
    pub fn ends_at(&self) -> Timestamp {
        self.since
            .checked_add(Self::lasts())
            .unwrap_or(Timestamp::MAX)
    }

    /// Whether the lock is over at `now`: it ended by itself, and a daily job ends it.
    #[must_use]
    pub fn is_over(&self, now: Timestamp) -> bool {
        self.ends_at() <= now
    }

    /// The latest moment a lock may have been taken to be over at `now`: what the store asks for
    /// the locks the daily job ends, the same rule as [`Self::is_over`].
    #[must_use]
    pub fn over_when_taken_by(now: Timestamp) -> Timestamp {
        now.checked_sub(Self::lasts()).unwrap_or(Timestamp::MIN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::SequentialIds;

    #[test]
    fn doc_07_a_file_lock_is_over_after_seven_days() {
        let mut ids = SequentialIds::default();
        let since = Timestamp::from_second(1_000_000).unwrap();
        let lock = FileLock {
            document: DocumentId::generate(&mut ids).unwrap(),
            holder: UserId::generate(&mut ids),
            since,
        };
        let day = crate::time::days(1);
        let almost = since
            .checked_add(crate::time::days(FILE_LOCK_DAYS) - day)
            .unwrap();
        assert!(!lock.is_over(almost));
        assert!(lock.is_over(lock.ends_at()));
        // The store finds by the same rule the locks that are over.
        assert_eq!(FileLock::over_when_taken_by(lock.ends_at()), since);
    }
}
