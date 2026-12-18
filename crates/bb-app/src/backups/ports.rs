//! The ports of backups: the files (the server copies the database and the files and writes the
//! archive) and the records of the backups (the store), with what it remembers of the keys that
//! open them.

use bb_core::backup::form::BackupForm;
use bb_core::backup::name::{BackupName, Purpose};
use bb_core::backup::run::{BackupRun, CreatedFile};
use bb_core::security_log::Digest;
use bb_core::technical::TechnicalName;
use bb_core::version::Version;
use std::path::{Path, PathBuf};
use std::task::Poll;

use jiff::Timestamp;

use super::FilesRoom;
use crate::agent_work::Pause;
use crate::ports::{BoxFuture, ChangeStore};
use crate::store_macros::{reads, writes};

/// The stored files of the installation as a backup reads them and a restore writes them
/// (ADR-0046 decision 1, ADR-0052 decision 12), wherever they lie: the file adapter knows where;
/// the store of the database does not.
pub trait StoredFileCopies: Send + Sync {
    /// The stored file with this hash and its preview as files on this computer, each with its
    /// path inside the `files` member of the backup (`/` between the parts): the files themselves,
    /// or checked copies made in `work`. What is not there is left out.
    fn fetch<'a>(
        &'a self,
        hash: Digest,
        work: &'a Path,
    ) -> BoxFuture<'a, std::io::Result<Vec<(String, PathBuf)>>>;

    /// What the stored files with these hashes take in a backup beyond their sizes in the database:
    /// their previews, and whether they are read where they lie or copied into the work folder
    /// first (ADR-0046, "Room before the copy").
    fn room<'a>(&'a self, hashes: &'a [Digest]) -> BoxFuture<'a, std::io::Result<FilesRoom>>;

    /// Puts the file at `local` back under its path inside the `files` member, into the store the
    /// settings name; one that is there already stays. `local` may be gone afterwards.
    fn put_back<'a>(&'a self, path: &'a str, local: &'a Path)
    -> BoxFuture<'a, std::io::Result<()>>;
}

/// Which of the two folders of an installation a backup lies in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupFolder {
    /// The one new backups go into: the folder the setting `backups.folder` names, or the backups
    /// folder of the data folder when it names none.
    OfTheSettings,
    /// The backups folder of the data folder while the setting names another one: the backups made
    /// before an upgrade, and what was made there before the setting was changed.
    OfTheDataFolder,
}

/// A backup file in one of the folders of the backups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupFile {
    /// Its name.
    pub name: BackupName,
    /// Its size in bytes.
    pub size: u64,
    /// Where it lies.
    pub folder: BackupFolder,
}

/// What a job asks while a piece of its work may take longer than its lease, so the job keeps its
/// lease (ADR-0017): a copy of a large database or a step that finishes a removal on a large
/// organization takes longer than any fixed lease, and another server must not take the job and
/// do the work twice meanwhile.
pub struct KeepLease<'a> {
    /// How often the lease is renewed: well within its length.
    pub every: std::time::Duration,
    /// Renews the lease; `false` when another worker holds the job now, and the work stops.
    pub renew: Box<dyn Fn() -> BoxFuture<'a, bool> + Send + Sync + 'a>,
}

impl KeepLease<'_> {
    /// Runs `work` while the lease of its job is renewed every [`KeepLease::every`], with time
    /// passing by `pause`; `None` when another worker holds the job now, and `work` was stopped
    /// (dropped).
    pub async fn while_kept<T>(
        self,
        work: impl Future<Output = T>,
        pause: &dyn Pause,
    ) -> Option<T> {
        let mut work = std::pin::pin!(work);
        loop {
            // The lease was taken or renewed just now: the first renewal comes after `every`.
            let mut over = pause.pause(self.every);
            let done = std::future::poll_fn(|context| {
                if let Poll::Ready(done) = work.as_mut().poll(context) {
                    return Poll::Ready(Some(done));
                }
                over.as_mut().poll(context).map(|()| None)
            })
            .await;
            if let Some(done) = done {
                return Some(done);
            }
            if !(self.renew)().await {
                return None;
            }
        }
    }
}

/// The backup files. `folder` is the folder the setting `backups.folder` names, or `None` for the
/// backups folder of the data folder.
pub trait BackupFiles: Send + Sync {
    /// Creates a backup into the folder while people go on working (ADR-0046, decision 2); with
    /// `keep`, the lease of the job that makes it is renewed while it works. A backup that cannot
    /// be made in `form` is not made at all.
    fn create<'a>(
        &'a self,
        folder: Option<String>,
        form: BackupForm,
        purpose: Purpose,
        now: Timestamp,
        keep: Option<KeepLease<'a>>,
    ) -> BoxFuture<'a, std::io::Result<CreatedFile>>;

    /// Writes `form` into the file of the data folder that the backup before an upgrade reads
    /// (ADR-0046); nothing is written when the file says it already.
    fn remember_form(&self, form: BackupForm) -> BoxFuture<'_, std::io::Result<()>>;

    /// The backups whose names Bugaboo reads, newest first: those in the folder and, when it names
    /// another one, those in the backups folder of the data folder too, each file once.
    fn list(&self, folder: Option<String>) -> BoxFuture<'_, std::io::Result<Vec<BackupFile>>>;

    /// Deletes a backup that [`Self::list`] gave for the same `folder`.
    fn delete(
        &self,
        folder: Option<String>,
        file: BackupFile,
    ) -> BoxFuture<'_, std::io::Result<()>>;

    /// Deletes from the folder what a backup that never finished left behind (the program was
    /// stopped while it copied): the copy beside a name and the empty file that held the name.
    /// What cannot be deleted stays for the next time.
    fn remove_leftovers(&self, folder: Option<String>) -> BoxFuture<'_, ()>;

    /// Whether the system says that `folder` lies on a share of another computer (a mapped
    /// network drive, a mounted share). `false` when it cannot tell.
    fn on_another_computer(&self, folder: &str) -> bool {
        let _ = folder;
        false
    }
}

/// No backup files: every call fails. What the services have until the server gives them the
/// real ones, and what the tests of other parts run with.
pub struct NoBackupFiles;

fn none<T>() -> std::io::Result<T> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "this server keeps no backups",
    ))
}

impl BackupFiles for NoBackupFiles {
    fn create<'a>(
        &'a self,
        _folder: Option<String>,
        _form: BackupForm,
        _purpose: Purpose,
        _now: Timestamp,
        _keep: Option<KeepLease<'a>>,
    ) -> BoxFuture<'a, std::io::Result<CreatedFile>> {
        Box::pin(async { none() })
    }

    fn remember_form(&self, _form: BackupForm) -> BoxFuture<'_, std::io::Result<()>> {
        Box::pin(async { none() })
    }

    fn list(&self, _folder: Option<String>) -> BoxFuture<'_, std::io::Result<Vec<BackupFile>>> {
        Box::pin(async { none() })
    }

    fn delete(
        &self,
        _folder: Option<String>,
        _file: BackupFile,
    ) -> BoxFuture<'_, std::io::Result<()>> {
        Box::pin(async { none() })
    }

    fn remove_leftovers(&self, _folder: Option<String>) -> BoxFuture<'_, ()> {
        Box::pin(async {})
    }
}

/// What the use cases of backups need from storage: the records of the backups (migration 54),
/// and which keys were exported (migration 88).
pub trait BackupStore: ChangeStore + 'static {
    reads! {
        /// The newest `limit` records of backups created and restored, newest first.
        fn backup_runs(limit: u64) -> Vec<BackupRun>;
        /// When the newest master key of the installation was exported; `None` when it never was.
        fn newest_key_exported_at() -> Option<Timestamp>;
        /// The version of the setting of the encryption: 0 until its first change.
        fn backup_encryption_version() -> i64;
    }

    writes! {
        /// Adds the record of a backup.
        fn insert_backup_run(run: &BackupRun) -> ();
        /// Holds the asks for a backup until the end of the change: two asks at the same moment
        /// cannot both find no backup asked for that is not made yet.
        fn lock_backup_asks() -> ();
        /// Remembers that the master key with this ID was exported at `at`.
        fn put_key_export(key: &TechnicalName, at: Timestamp) -> ();
        /// Forgets the export of a master key that was dropped.
        fn forget_key_export(key: &TechnicalName) -> ();
        /// Counts the version of the setting of the encryption up; `false` when it is not at
        /// `version`.
        fn count_backup_encryption_up(version: Version) -> bool;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::KeepLease;
    use crate::tests::agent_waiting::RuntimePause;

    /// Renews every millisecond and counts the renewals; `held` is what each renewal answers.
    fn keep(renewed: &AtomicUsize, held: bool) -> KeepLease<'_> {
        KeepLease {
            every: Duration::from_millis(1),
            renew: Box::new(move || {
                renewed.fetch_add(1, Ordering::SeqCst);
                Box::pin(async move { held })
            }),
        }
    }

    #[tokio::test]
    async fn adr_0017_work_that_keeps_its_lease_is_renewed_and_stops_when_another_worker_has_it() {
        // While the worker holds the job, the lease is renewed and the work ends.
        let renewed = AtomicUsize::new(0);
        let done = keep(&renewed, true)
            .while_kept(
                async {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                    7
                },
                &RuntimePause,
            )
            .await;
        assert_eq!(done, Some(7));
        assert!(renewed.load(Ordering::SeqCst) > 0, "the lease was renewed");
        // Work that ends before the first renewal is not held up.
        let early = AtomicUsize::new(0);
        assert_eq!(
            keep(&early, true)
                .while_kept(async { 8 }, &RuntimePause)
                .await,
            Some(8)
        );
        assert_eq!(early.load(Ordering::SeqCst), 0);
        // Once another worker has it, the work stops at the next renewal.
        let lost = AtomicUsize::new(0);
        let stopped = keep(&lost, false)
            .while_kept(std::future::pending::<()>(), &RuntimePause)
            .await;
        assert_eq!(stopped, None);
        assert_eq!(lost.load(Ordering::SeqCst), 1);
    }
}
