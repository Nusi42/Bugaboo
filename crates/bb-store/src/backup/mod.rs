//! Backups (OPS-07, ADR-0046): making one while people work, and restoring one into an empty
//! database of the same kind with the server stopped.
//!
//! What a backup is, is described once in [`bb_core::backup`]. Here is what touches the disk and
//! the database: the copy of the database, one routine per database (`copy.rs`), the archive
//! (`archive.rs`) and its encryption (`encrypted.rs`), the folder the work is done in (`work.rs`),
//! the records of the backups made and restored (`runs.rs`) and the restore (`restore.rs`).

mod archive;
mod catalog;
mod copy;
mod encrypted;
mod fill;
mod folder;
mod restore;
mod runs;
mod seal;
mod value;
mod work;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bb_app::backups::{BackupSize, DiskRoom, StoredFileCopies};
use bb_core::backup::DatabaseKind;
use bb_core::backup::form::BackupForm;
use bb_core::backup::manifest::{AppliedMigration, BackupProblem, FORMAT, LogHead, Manifest};
use bb_core::backup::member::{self, MemberName};
use bb_core::backup::name::{BackupName, Purpose};
use bb_core::backup::run::CreatedFile;
use bb_core::hex;
use bb_core::security_log::Digest;
use bb_core::technical::TechnicalName;
use jiff::Timestamp;

use crate::db::{Database, Dialect};
use crate::error::StoreError;
use crate::keys::{KeyRing, MasterKey};

pub use encrypted::{key_needed, needs_key};
pub use folder::{Elsewhere, FolderBackups, FolderOf, RuntimePause, WriteForm, backups_of};
pub(crate) use restore::put_back_before_upgrade;
pub use restore::{RestoreFailure, RestoreInput, RestoreReport, RestoreTarget, restore};
use work::{OwnHold, WorkFolder};

/// The version of Bugaboo that makes a backup, as its name and manifest say.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Writes the whole replay list at a path for the account alone, made new and moved into place
/// (with its folder when that is missing). The data folder knows how to make a file private; the
/// store does not.
pub type ReplayWriter = Arc<dyn Fn(&Path, &[u8]) -> std::io::Result<()> + Send + Sync>;

/// Where a backup goes and what it copies besides the database.
#[derive(Clone)]
pub struct BackupPlaces {
    /// The folder of the backups (`backups/` of the data folder, or the one an administrator
    /// named). It must be the owner's only. Only the finished file goes there, written as
    /// `<name>.partial` until it is whole: encrypted when the backup is (SEC-20).
    pub folder: PathBuf,
    /// The folder in the data folder, on the disk of the live data, that a backup and a restore
    /// work in (`backups/` of the data folder): the copy of the database, the stored files and the
    /// replay list lie there unencrypted while they are worked on, and never in [`Self::folder`]
    /// when that is another disk.
    pub work: PathBuf,
    /// The stored files, wherever they lie.
    pub files: Arc<dyn StoredFileCopies>,
    /// The replay list of the data folder (ADR-0044, decision 8). A list that is not there is an
    /// empty one.
    pub replay_list: PathBuf,
    /// How a restore writes the merged replay list.
    pub write_replay_list: ReplayWriter,
    /// The keys of the installation: a backup carries a seal and the check values of its master
    /// keys, and a restore checks both before anything changes.
    pub keys: Arc<KeyRing>,
    /// How many bytes are free on the disks of [`Self::work`] and [`Self::folder`]: a backup checks
    /// that both have room for what it writes there before it begins.
    pub free_room: FreeRoom,
}

/// How many bytes are free on the disks of the work folder of a backup and of the folder of the
/// backups (in this order), and whether the two are on one disk.
pub type FreeRoom = fn(&Path, &Path) -> std::io::Result<DiskRoom>;

/// A backup that was created.
#[derive(Clone, Debug)]
pub struct CreatedBackup {
    /// Its name, size and checksum.
    pub file: CreatedFile,
    /// The file.
    pub path: PathBuf,
    /// The newest place and hash of the security log in it.
    pub log_head: Option<(i64, Digest)>,
}

fn io(error: std::io::Error) -> StoreError {
    StoreError::Backup(error)
}

/// What a file that is no backup of Bugaboo, or cannot be read as one, is refused with.
fn unreadable() -> StoreError {
    StoreError::BackupRefused(BackupProblem::Unreadable)
}

/// The kind of database a dialect is, as a backup names it.
const fn kind_of(dialect: Dialect) -> DatabaseKind {
    match dialect {
        Dialect::Sqlite => DatabaseKind::Sqlite,
        Dialect::Postgres => DatabaseKind::Postgres,
    }
}

/// The backups in `folder` whose names this program reads, newest first.
///
/// # Errors
/// Fails when the folder cannot be read.
pub fn backups_in(folder: &Path) -> Result<Vec<(BackupName, PathBuf, u64)>, StoreError> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(io)? {
        let entry = entry.map_err(io)?;
        let data = entry.metadata().map_err(io)?;
        let name = entry.file_name();
        let parsed = name.to_str().and_then(BackupName::parse);
        // An empty file is a name being taken by a backup that is still copied (`place_new`).
        if let (true, true, Some(parsed)) = (data.is_file(), data.len() > 0, parsed) {
            found.push((parsed, entry.path(), data.len()));
        }
    }
    found.sort_by_key(|(name, _, _)| std::cmp::Reverse(name.moment));
    Ok(found)
}

/// How many seconds back a name is looked for when backups follow each other within a second.
const NAME_TRIES: i64 = 60;

/// Runs `take` with the names that are free at `moment` or a few seconds before, until one is not
/// taken: an earlier moment keeps the promise of the name (every change saved before it is in the
/// backup), a later one would not. A backup made at the same moment beside this one (the command
/// line beside the server) that takes a name first makes this one take the next (M9-F17).
fn under_free_name<T>(
    folder: &Path,
    purpose: Purpose,
    moment: Timestamp,
    mut take: impl FnMut(&BackupName, PathBuf) -> std::io::Result<T>,
) -> Result<(BackupName, T), StoreError> {
    for back in 0..NAME_TRIES {
        let earlier = moment
            .checked_sub(jiff::SignedDuration::from_secs(back))
            .map_err(|_| StoreError::Corrupt("the moment of a backup"))?;
        let name = BackupName::new(purpose, earlier, VERSION);
        let target = folder.join(name.to_string());
        match take(&name, target) {
            Ok(taken) => return Ok((name, taken)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(io(error)),
        }
    }
    Err(io(std::io::ErrorKind::AlreadyExists.into()))
}

/// Puts the finished archive `staged` into `folder` under the first name that is free
/// ([`under_free_name`]).
fn place_under_free_name(
    staged: &Path,
    folder: &Path,
    purpose: Purpose,
    moment: Timestamp,
) -> Result<(BackupName, PathBuf), StoreError> {
    under_free_name(folder, purpose, moment, |_, target| {
        place_backup(staged, &target).map(|()| target)
    })
}

/// The new file `<name>.partial` in `folder` that a backup is written into, for the owner only and
/// held while it is written ([`held_new`]), so that [`left_behind`] leaves it alone. A name that
/// is taken, by a backup or by the copy of one, is passed over for the next.
fn new_partial(
    folder: &Path,
    purpose: Purpose,
    moment: Timestamp,
) -> Result<(PathBuf, std::fs::File), StoreError> {
    let (_, taken) = under_free_name(folder, purpose, moment, |_, target| {
        if std::fs::symlink_metadata(&target).is_ok() {
            return Err(std::io::ErrorKind::AlreadyExists.into());
        }
        let partial = partial_of(&target);
        held_new(&partial, &archive::private_new()).map(|file| (partial, file))
    })?;
    Ok(taken)
}

/// How a new file of a backup or of [`place_new`] is made for its owner only: the options it is
/// opened with (its mode on Unix), and what is done to it at once after it is made (its access
/// list on Windows). The file is always made new: [`NewPrivateFile::create`] asks for that itself,
/// whatever the options say.
#[derive(Clone, Debug)]
pub struct NewPrivateFile {
    /// The options of the opening.
    pub options: std::fs::OpenOptions,
    /// Done to the file at once after it is made.
    pub then: fn(&Path),
}

impl NewPrivateFile {
    /// Makes the new file `path`; it fails when anything is there by that name.
    fn create(&self, path: &Path) -> std::io::Result<std::fs::File> {
        let file = self
            .options
            .clone()
            .write(true)
            .create_new(true)
            .open(path)?;
        (self.then)(path);
        Ok(file)
    }
}

/// The new file `path`, made as `new` says and held while the returned file is open: a backup or
/// a copy writes it. A hold that cannot be taken counts as a name that is taken, and the file goes.
fn held_new(path: &Path, new: &NewPrivateFile) -> std::io::Result<std::fs::File> {
    let file = new.create(path)?;
    if file.try_lock().is_ok() {
        return Ok(file);
    }
    // The file is ours, made just now, but the cleanup of another backup holds it for the moment
    // it looks whether it is left behind: it goes, and the next name is taken.
    drop(file);
    if let Err(error) = std::fs::remove_file(path) {
        tracing::warn!(cause = %error, "a file a backup made and let go stays; a later backup deletes it");
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}

/// How long a `<name>.partial` that nobody holds must stand unchanged before it counts as left
/// behind: a backup makes the file and takes its hold a moment later ([`held_new`]), and the
/// cleanup of another backup in that moment must not take it.
const PARTIAL_GRACE: std::time::Duration = std::time::Duration::from_mins(1);

/// Whether `path` is a `<name>.partial` of a backup that nobody holds and that did not change for
/// [`PARTIAL_GRACE`]: what a backup or a copy whose program was killed left. A file that is written
/// now is held ([`held_new`]), in this program or another, and one made just now is new. The one
/// rule by which a `.partial` is cleared away.
fn left_behind(path: &Path) -> bool {
    let ours = path
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(PARTIAL))
        .and_then(BackupName::parse)
        .is_some();
    ours && unchanged_for(path, PARTIAL_GRACE)
        && std::fs::File::open(path).is_ok_and(|file| file.try_lock().is_ok())
}

/// Whether the file `path` is there and did not change for `age`.
fn unchanged_for(path: &Path, age: std::time::Duration) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|data| {
        data.is_file()
            && data
                .modified()
                .ok()
                .and_then(|changed| std::time::SystemTime::now().duration_since(changed).ok())
                .is_some_and(|since| since >= age)
    })
}

/// Deletes from `folder` every `<name>.partial` that no backup holds ([`left_behind`]). Nothing
/// in it can be read without the keys when the backup was encrypted, and none of it is listed; the
/// next backup into the folder clears it away. A file that cannot be deleted is left for the next
/// time.
fn remove_partials(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if left_behind(&path)
            && let Err(error) = std::fs::remove_file(&path)
        {
            tracing::warn!(cause = %error, "a file left by a backup that never finished stays");
        }
    }
}

/// What a file being copied under a name of its own carries after that name, until it is renamed
/// onto the name ([`place_new`]).
pub const PARTIAL: &str = ".partial";

/// Puts the finished archive `staged` at `target`, which must not be there, through [`place_new`]
/// with a hard link and files for the owner only.
fn place_backup(staged: &Path, target: &Path) -> std::io::Result<()> {
    place_new(
        staged,
        target,
        |from, to| std::fs::hard_link(from, to),
        &archive::private_new(),
    )
}

/// Puts the file `staged` at `target`, which must not be there, and never shows it half written
/// under that name: the one way Bugaboo places a new file that must not replace one (a backup, a
/// copy of the key files, the setup code). A `staged` that is `<target>.partial` already is renamed
/// instead of copied.
///
/// `link` is tried first: a hard link fails when the name is taken, so two writers can never
/// take one name. A drive without links (FAT32, exFAT, some network drives) makes it fail for
/// another reason: then the name is taken by an empty file made new as `new` says (which fails
/// with `AlreadyExists` when the name is taken, as the link does), the copy goes into
/// `<target>.partial`, also made new so, and that file is renamed over the empty one
/// (M9-F16). Until then the name holds an empty file, which [`backups_in`] does not list. A copy
/// that fails takes both files back.
///
/// # Errors
/// `AlreadyExists` when `target` is there, and the errors of the disk.
pub fn place_new(
    staged: &Path,
    target: &Path,
    link: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
    new: &NewPrivateFile,
) -> std::io::Result<()> {
    match link(staged, target) {
        Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => {
            drop(new.create(target)?);
            let beside = partial_of(target);
            // A backup is written into that file itself (`new_partial`): it is only renamed.
            let copied = if staged == beside {
                std::fs::rename(&beside, target)
            } else {
                // Held until it has its name, so nobody takes it for one left behind.
                copy_whole(staged, &beside, new).and_then(|_held| std::fs::rename(&beside, target))
            };
            if copied.is_err() {
                let _ = std::fs::remove_file(&beside);
                let _ = std::fs::remove_file(target);
            }
            copied
        }
        other => other,
    }
}

/// The file beside `target` that its copy goes into.
fn partial_of(target: &Path) -> PathBuf {
    let mut beside = target.as_os_str().to_owned();
    beside.push(PARTIAL);
    PathBuf::from(beside)
}

/// Copies `staged` into the new file `copy` made as `new` says and held ([`held_new`]), waits
/// until it is on disk, and returns it, still held.
fn copy_whole(staged: &Path, copy: &Path, new: &NewPrivateFile) -> std::io::Result<std::fs::File> {
    let mut file = held_new(copy, new)?;
    std::io::copy(&mut std::fs::File::open(staged)?, &mut file)?;
    file.sync_all()?;
    Ok(file)
}

/// How long a copy beside a backup's name, or the empty file that holds the name, may stand
/// unchanged before it counts as left behind by a backup that never finished (the program was
/// stopped while it copied). A copy that runs writes its file all the time; an hour is far more
/// than any file system waits before it shows the time of the last write.
const LEFTOVER_AFTER: std::time::Duration = std::time::Duration::from_hours(1);

/// Deletes from `folder` what a backup that never finished left there: a copy `<name>.partial`
/// that nobody holds ([`left_behind`]), and the empty file that held its name once it has not
/// changed for [`LEFTOVER_AFTER`] and its copy is gone or left behind too; and the work folder of a
/// backup whose program was killed, once nothing in it changed for as long. Nothing else is
/// touched, and a file that cannot be deleted is left for the next time.
pub fn remove_leftovers(folder: &Path) {
    work::remove_stale(folder, LEFTOVER_AFTER);
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let empty_name = BackupName::parse(&name).is_some()
            && entry
                .metadata()
                .is_ok_and(|data| data.is_file() && data.len() == 0);
        let left = left_behind(&path) || {
            let copy = partial_of(&path);
            empty_name
                && unchanged_for(&path, LEFTOVER_AFTER)
                && (!copy.exists() || left_behind(&copy))
        };
        if left && let Err(error) = std::fs::remove_file(&path) {
            tracing::warn!(cause = %error, "a file left by a backup that never finished stays");
        }
    }
}

impl Database {
    /// Creates a backup in `places.folder` while people go on working (ADR-0046, decisions 1 and
    /// 2), encrypted or not as `form` says: the copy of the database, then the files it points to
    /// (a file uploaded after the copy is not in it, so nothing in the backup points to a missing
    /// file), and a copy of the replay list. No key goes in. The work is done in `places.work`; the
    /// folder of the backups gets only the archive, as `<name>.partial` until it is whole. The file
    /// appears whole or not at all. The files are written on blocking threads, never on a worker of
    /// the runtime.
    ///
    /// Before the first byte is copied, the master keys the backup needs are named in the list of
    /// the keys of backups ([`KeyRing::keep_for_backup`]): the newest, which wraps the key of an
    /// encrypted backup, and those that wrap the stored secrets the copy takes. After the copy they
    /// are named again, for a rotation that ran while it was made. A rotation never drops them.
    ///
    /// # Errors
    /// Fails when the database or a file cannot be read or the backup cannot be written; nothing
    /// is left behind then, nor when the future is dropped before it is done. What cannot be
    /// encrypted fails; nothing falls back to the other form.
    pub async fn create_backup(
        &self,
        places: &BackupPlaces,
        form: BackupForm,
        purpose: Purpose,
        now: Timestamp,
    ) -> Result<CreatedBackup, StoreError> {
        // Held to the end: meanwhile a rotation retires no master key and none is dropped, since
        // the copy may hold secrets wrapped by any key that is there while it is made.
        let keys = Arc::clone(&places.keys);
        let _copying = work::blocking(move || keys.copying()).await?;
        let newest = self.keep_keys_for_backup(&places.keys, None).await?;
        let (near, target) = (places.work.clone(), places.folder.clone());
        let work = work::blocking(move || {
            remove_partials(&target);
            WorkFolder::new(&near)
        })
        .await?;
        let made = {
            let _hold = OwnHold::of(&work);
            self.create_in(&work, places, newest, form, purpose, now)
                .await
        };
        // The folder goes with its last holder anyway; a failure to wait for that here is no
        // failure of the backup.
        let removed = work::blocking(move || {
            work.remove_now();
            Ok(())
        })
        .await;
        if let Err(error) = removed {
            tracing::warn!(cause = %error, "the work folder of a backup was not deleted at once");
        }
        made
    }

    /// Names the newest master key and the keys of the stored secrets in the list of the keys of
    /// backups, and returns the newest. After the copy (`since` is the newest key before it) every
    /// key made since is named too: the copy may hold secrets that a rotation wrapped with it.
    async fn keep_keys_for_backup(
        &self,
        keys: &Arc<KeyRing>,
        since: Option<TechnicalName>,
    ) -> Result<MasterKey, StoreError> {
        let in_use = self.key_ids_in_use().await?;
        let keys = Arc::clone(keys);
        work::blocking(move || keys.keep_for_backup(&in_use, since.as_ref())).await
    }

    /// Refuses a backup when a disk it writes to has no room for it, with [`DISK_KEPT_FREE_BYTES`]
    /// left free besides ([`BackupSize::refusal`]): the disk of the work folder for the copy of the
    /// database, and for the copies of the stored files and their previews when they are fetched
    /// from elsewhere; the disk of the folder of the backups for the archive.
    ///
    /// [`DISK_KEPT_FREE_BYTES`]: bb_core::files::DISK_KEPT_FREE_BYTES
    async fn check_room(&self, places: &BackupPlaces) -> Result<(), StoreError> {
        let work = &places.work;
        let database = self.size_in_bytes().await?;
        let hashes = self.stored_file_hashes().await?;
        let files = places.files.room(&hashes).await.map_err(io)?;
        let size = BackupSize {
            database,
            files: self.stored_bytes().await?.saturating_add(files.previews),
            in_place: files.in_place,
        };
        let (free_room, at, folder) = (places.free_room, work.clone(), places.folder.clone());
        let disks = work::blocking(move || free_room(&at, &folder).map_err(io)).await?;
        match size.refusal(&disks, work, &places.folder) {
            Some(no_room) => Err(StoreError::BackupNoRoom(no_room)),
            None => Ok(()),
        }
    }

    async fn create_in(
        &self,
        work: &Arc<WorkFolder>,
        places: &BackupPlaces,
        newest: MasterKey,
        form: BackupForm,
        purpose: Purpose,
        now: Timestamp,
    ) -> Result<CreatedBackup, StoreError> {
        // The name the backup is made for; it is placed under it or a second or two before.
        let name = BackupName::new(purpose, now, VERSION);
        let kind = kind_of(self.dialect());
        let copy = work.path().join(kind.member());
        self.check_room(places).await?;
        let copied = self.copy_into(&copy, work).await?;
        self.keep_keys_for_backup(&places.keys, Some(newest.id().clone()))
            .await?;
        let wrapped_by = match form {
            BackupForm::Encrypted => Some(newest),
            BackupForm::Open => None,
        };
        let stored = fetch_files(places, &copied.files, &work.path().join(FETCHED)).await;
        let (work, places) = (Arc::clone(work), places.clone());
        work::blocking(move || {
            let made = Made {
                copied: &copied,
                stored: &stored,
                name: &name,
                kind,
            };
            archive_and_place(&work, &places, wrapped_by.as_ref(), &made)
        })
        .await
    }
}

/// The folder of the work folder that copies of stored files are fetched into.
const FETCHED: &str = "fetched";

/// The stored files the database points to, as files on this computer with their paths in the
/// backup. A file that is missing (taken away while the backup ran, or lost before) or that the
/// store gives with other bytes is left out, and the log says so: the backup goes on without it.
async fn fetch_files(
    places: &BackupPlaces,
    hashes: &[Digest],
    work: &Path,
) -> Vec<(String, PathBuf)> {
    let mut stored = Vec::new();
    for hash in hashes {
        match places.files.fetch(*hash, work).await {
            Ok(found) if found.is_empty() => tracing::warn!(
                file = %hex::encode(hash.as_bytes()),
                "a stored file is missing and is not in the backup"
            ),
            Ok(found) => stored.extend(found),
            Err(error) => tracing::error!(
                file = %hex::encode(hash.as_bytes()),
                cause = %error,
                "a stored file could not be read and is not in the backup"
            ),
        }
    }
    stored
}

/// Every file below `folder`, with its path inside it (`/` between the parts); none when the
/// folder is not there.
pub(super) fn files_below(folder: &Path) -> Result<Vec<(String, PathBuf)>, StoreError> {
    let mut found = Vec::new();
    let mut folders = vec![(String::new(), folder.to_path_buf())];
    while let Some((prefix, folder)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries {
            let entry = entry.map_err(io)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            if entry.file_type().map_err(io)?.is_dir() {
                folders.push((path, entry.path()));
            } else {
                found.push((path, entry.path()));
            }
        }
    }
    Ok(found)
}

/// What a backup has made in its work folder before its archive is written.
struct Made<'a> {
    copied: &'a copy::Copied,
    stored: &'a [(String, PathBuf)],
    name: &'a BackupName,
    kind: DatabaseKind,
}

/// The rest of a backup once its copy of the database is in `work`: the replay list and the files
/// beside it, then the archive with its manifest, written into `<name>.partial` in the folder of
/// the backups (encrypted with a key that `wrapped_by` wraps, or open when there is none) and
/// renamed onto its name once it is whole, while nobody can drop that key. Blocking.
fn archive_and_place(
    work: &WorkFolder,
    places: &BackupPlaces,
    wrapped_by: Option<&MasterKey>,
    made: &Made<'_>,
) -> Result<CreatedBackup, StoreError> {
    let (sources, mut manifest) = sources_and_manifest(work, places, wrapped_by, made)?;
    let name = made.name;
    let (partial, file) = new_partial(&places.folder, name.purpose, name.moment)?;
    let written = archive::write_to(&file, &mut manifest, &sources, &places.keys, wrapped_by);
    let place = || {
        let (size, checksum) = written?;
        if work.let_go() {
            // Stopped while the archive was written: nobody records it, and a second backup may
            // be under way for the same job.
            return Err(io(std::io::Error::other("the backup was stopped")));
        }
        let put = || place_under_free_name(&partial, &places.folder, name.purpose, name.moment);
        let named = match wrapped_by {
            Some(master) => places.keys.while_kept(master.id(), put)?,
            None => put()?,
        };
        Ok((named, size, checksum))
    };
    let outcome = place();
    // The name holds the archive now (a link), or the file was renamed onto it; what is left under
    // the name of the copy goes, as it goes after a failure.
    drop(file);
    if let Err(error) = std::fs::remove_file(&partial)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(cause = %error, "the copy of a backup stays beside it; the next backup deletes it");
    }
    let ((name, target), size, checksum) = outcome?;
    Ok(CreatedBackup {
        file: CreatedFile {
            name,
            size,
            checksum,
        },
        path: target,
        log_head: made.copied.log_head,
    })
}

/// The members of a backup (the copy of the database, the replay list copied into `work` and the
/// stored files) and its manifest, without their sizes and checksums yet. The manifest names the
/// master keys the backup needs: those of the stored secrets in its copy, and `wrapped_by`.
fn sources_and_manifest(
    work: &WorkFolder,
    places: &BackupPlaces,
    wrapped_by: Option<&MasterKey>,
    made: &Made<'_>,
) -> Result<(Vec<archive::Source>, Manifest), StoreError> {
    let member_name =
        |text: &str| MemberName::parse(text).map_err(|_| StoreError::Corrupt("a member"));
    let replay = work.path().join(member::REPLAY_LIST);
    match std::fs::copy(&places.replay_list, &replay) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::write(&replay, b"").map_err(io)?;
        }
        other => {
            other.map_err(io)?;
        }
    }
    let (copied, kind, name) = (made.copied, made.kind, made.name);
    let mut sources = vec![
        archive::Source {
            name: member_name(kind.member())?,
            path: work.path().join(kind.member()),
            measured: copied.measured,
        },
        archive::Source {
            name: member_name(member::REPLAY_LIST)?,
            path: replay,
            measured: None,
        },
    ];
    for (path, source) in made.stored {
        sources.push(archive::Source {
            name: MemberName::of_file(path)
                .map_err(|_| StoreError::Corrupt("the path of a stored file"))?,
            path: source.clone(),
            measured: None,
        });
    }
    let mut needed_keys: Vec<String> = Vec::new();
    for id in copied
        .secret_keys
        .iter()
        .chain(wrapped_by.map(MasterKey::id))
    {
        if !needed_keys.iter().any(|named| named == id.as_str()) {
            needed_keys.push(id.as_str().to_owned());
        }
    }
    let manifest = Manifest {
        format: FORMAT,
        version: name.version.clone(),
        database: kind,
        moment: name.moment,
        migrations: copied
            .migrations
            .iter()
            .map(|record| AppliedMigration {
                version: record.version,
                name: record.name.as_str().to_owned(),
                checksum: hex::encode(record.checksum.as_bytes()),
            })
            .collect(),
        security_log_head: copied.log_head.map(|(seq, hash)| LogHead::new(seq, &hash)),
        keys: seal::key_checks(&places.keys)?,
        needed_keys: Some(needed_keys),
        members: Vec::new(),
    };
    Ok((sources, manifest))
}

#[cfg(test)]
#[path = "../tests/backup.rs"]
pub(crate) mod tests;
