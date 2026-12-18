//! What guards a backup while it is made (SEC-20, OPS-07): the room on the disks it writes to, the
//! master keys a rotation would retire while it copies, and the `.partial` file it is
//! written into.

use std::sync::atomic::AtomicU64;

use bb_app::backups::{FilesRoom, NoRoomForBackup};
use bb_core::files::{DISK_KEPT_FREE_BYTES, MEGABYTE, MediaType, PreviewStatus, StoredFile};

use super::super::copy::during::{DURING_COPY, Hook, Moment};
use super::keys::{mail, restores_the_secret, stored_file};
use super::*;

/// The names of the master keys there are, oldest first.
fn key_names(installation: &Installation) -> Result<Vec<String>, Failure> {
    Ok(installation
        .keys()
        .ids()?
        .iter()
        .map(|id| id.as_str().to_owned())
        .collect())
}

/// A rotation of the master key at each of `moments` of the copy.
fn rotating_at(database: &Database, keys: &Arc<KeyRing>, moments: &'static [Moment]) -> Hook {
    let (database, keys) = (database.clone(), Arc::clone(keys));
    Arc::new(move |moment| {
        let (database, keys) = (database.clone(), Arc::clone(&keys));
        Box::pin(async move {
            if moments.contains(&moment) {
                database
                    .rotate_master_key(&keys, at(11))
                    .await
                    .expect("the rotation while the backup copies");
            }
        })
    })
}

#[tokio::test]
async fn sec_20_two_rotations_while_a_backup_copies_retire_no_key_of_its_copy() -> TestResult {
    for form in [BackupForm::Encrypted, BackupForm::Open] {
        each_database("sec_20_two_rotations_while_copying", async |db| {
            let mut installation = Installation::new(db)?;
            installation.form = form;
            let database = installation.open().await?;
            database
                .put_secret(&installation.keys(), &mail(), b"hunter2-mail", at(2))
                .await?;
            // The first rotation comes before the copy reads the database, so the copy holds the
            // secret wrapped by the second key; the second comes after, and would retire that key
            // if a backup that copies did not stop it.
            let hook = rotating_at(
                &database,
                &installation.keys(),
                &[Moment::Before, Moment::After],
            );
            let backup = DURING_COPY
                .scope(
                    hook,
                    installation.back_up(&database, Purpose::Regular, at(10)),
                )
                .await?;
            assert_eq!(key_names(&installation)?, ["k1", "k2", "k3"], "{form:?}");
            // The keys the copy may need stay through the next rotation too.
            database
                .rotate_master_key(&installation.keys(), at(12))
                .await?;
            assert!(key_names(&installation)?.contains(&"k2".to_owned()));
            database.close().await;
            restores_the_secret(&installation, &backup.path).await
        })
        .await?;
    }
    Ok(())
}

/// Disks whose free bytes a test sets before each backup: a stand-in of [`FreeRoom`], which cannot
/// hold a value of its own.
struct Disks {
    work: AtomicU64,
    folder: AtomicU64,
    one_disk: AtomicBool,
}

impl Disks {
    const fn new() -> Self {
        Self {
            work: AtomicU64::new(u64::MAX),
            folder: AtomicU64::new(u64::MAX),
            one_disk: AtomicBool::new(false),
        }
    }

    fn set(&self, work: u64, folder: u64, one_disk: bool) {
        self.work.store(work, Ordering::SeqCst);
        self.folder.store(folder, Ordering::SeqCst);
        self.one_disk.store(one_disk, Ordering::SeqCst);
    }

    fn room(&self) -> DiskRoom {
        DiskRoom {
            work: self.work.load(Ordering::SeqCst),
            folder: self.folder.load(Ordering::SeqCst),
            one_disk: self.one_disk.load(Ordering::SeqCst),
        }
    }
}

/// The size of the stored file of the room tests: far more than any disk of the tests has.
const LARGE: u64 = 64 * 1024 * MEGABYTE;

/// A stored file of [`LARGE`] bytes that the database names; its bytes are not on the disk, which
/// a backup notes and goes on.
async fn large_stored_file(database: &Database) -> Result<(), Failure> {
    database
        .put_stored_file(&StoredFile {
            hash: Digest::new([7; 32]),
            size: i64::try_from(LARGE)?,
            media_type: MediaType::unknown(),
            preview: PreviewStatus::Ready,
            created_at: at(1),
        })
        .await?;
    Ok(())
}

/// The stored files of the test as a store elsewhere has them: fetched into the work folder, each
/// with a preview of [`LARGE`] bytes.
struct FetchedFiles(Arc<dyn StoredFileCopies>);

impl StoredFileCopies for FetchedFiles {
    fn fetch<'a>(
        &'a self,
        hash: Digest,
        work: &'a Path,
    ) -> BoxFuture<'a, std::io::Result<Vec<(String, PathBuf)>>> {
        self.0.fetch(hash, work)
    }

    fn room<'a>(&'a self, hashes: &'a [Digest]) -> BoxFuture<'a, std::io::Result<FilesRoom>> {
        let previews = LARGE * u64::try_from(hashes.len()).unwrap_or(u64::MAX);
        Box::pin(async move {
            Ok(FilesRoom {
                previews,
                in_place: false,
            })
        })
    }

    fn put_back<'a>(
        &'a self,
        path: &'a str,
        local: &'a Path,
    ) -> BoxFuture<'a, std::io::Result<()>> {
        self.0.put_back(path, local)
    }
}

/// The refusal of a backup into `places`, which must be one for want of room.
async fn no_room(
    database: &Database,
    places: &BackupPlaces,
    form: BackupForm,
) -> Result<NoRoomForBackup, Failure> {
    let refused = database
        .create_backup(places, form, Purpose::Regular, at(10))
        .await
        .err()
        .ok_or("a backup without room was made")?;
    match refused {
        StoreError::BackupNoRoom(no_room) => Ok(no_room),
        other => Err(format!("another refusal: {other}").into()),
    }
}

#[tokio::test]
async fn ops_07_a_backup_without_room_for_its_copies_is_refused_before_it_copies() -> TestResult {
    each_database("ops_07_no_room", async |db| {
        let installation = Installation::new(db)?;
        let database = installation.open().await?;
        stored_file(&installation, &database).await?;
        // Room for the copies, but not for them and the room that is always kept free.
        let cramped = BackupPlaces {
            free_room: |_, _| {
                Ok(DiskRoom {
                    work: DISK_KEPT_FREE_BYTES + 1,
                    folder: DISK_KEPT_FREE_BYTES + 1,
                    one_disk: true,
                })
            },
            ..installation.places.clone()
        };
        let refused = no_room(&database, &cramped, installation.form).await?;
        assert!(
            refused.needed > DISK_KEPT_FREE_BYTES + 36,
            "the database and the file: {}",
            refused.needed
        );
        assert!(refused.folder.starts_with(&installation.places.work));
        // Nothing was written: no backup, no copy, no work folder.
        let left: Vec<_> = std::fs::read_dir(&installation.places.folder)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<Result<_, _>>()?;
        assert!(left.is_empty(), "{left:?}");
        // With room enough it is made.
        database
            .create_backup(
                &installation.places,
                installation.form,
                Purpose::Regular,
                at(11),
            )
            .await?;
        database.close().await;
        Ok(())
    })
    .await
}

static IN_PLACE: Disks = Disks::new();

#[tokio::test]
async fn ops_07_files_read_in_place_need_room_only_where_the_archive_goes() -> TestResult {
    each_database("ops_07_room_in_place", async |db| {
        let installation = Installation::new(db)?;
        let database = installation.open().await?;
        large_stored_file(&database).await?;
        let copy = database.size_in_bytes().await?;
        let places = BackupPlaces {
            free_room: |_, _| Ok(IN_PLACE.room()),
            ..installation.places.clone()
        };
        // The work folder has room for the copy of the database alone, and the backups go to
        // another disk with room for the archive: the files are read where they lie.
        IN_PLACE.set(DISK_KEPT_FREE_BYTES + copy * 2, u64::MAX, false);
        database
            .create_backup(&places, installation.form, Purpose::Regular, at(10))
            .await?;
        // The other disk without room for the archive refuses it, naming the folder of the backups.
        IN_PLACE.set(u64::MAX, DISK_KEPT_FREE_BYTES + LARGE, false);
        let refused = no_room(&database, &places, installation.form).await?;
        assert_eq!(refused.folder, installation.places.folder);
        assert!(refused.needed > DISK_KEPT_FREE_BYTES + LARGE);
        database.close().await;
        Ok(())
    })
    .await
}

static ONE_DISK: Disks = Disks::new();

#[tokio::test]
async fn ops_07_on_one_disk_a_backup_needs_room_for_its_copy_and_its_archive() -> TestResult {
    each_database("ops_07_room_one_disk", async |db| {
        let installation = Installation::new(db)?;
        let database = installation.open().await?;
        large_stored_file(&database).await?;
        let copy = database.size_in_bytes().await?;
        let places = BackupPlaces {
            free_room: |_, _| Ok(ONE_DISK.room()),
            ..installation.places.clone()
        };
        // Room for the archive, or for the copy, but not for both on the one disk.
        let free = DISK_KEPT_FREE_BYTES + LARGE + copy + copy / 2;
        ONE_DISK.set(free, free, true);
        let refused = no_room(&database, &places, installation.form).await?;
        assert!(refused.needed > free, "{} > {free}", refused.needed);
        assert!(refused.folder.starts_with(&installation.places.work));
        ONE_DISK.set(free + copy * 2, free + copy * 2, true);
        database
            .create_backup(&places, installation.form, Purpose::Regular, at(11))
            .await?;
        database.close().await;
        Ok(())
    })
    .await
}

static FETCHED: Disks = Disks::new();

#[tokio::test]
async fn ops_07_files_fetched_from_elsewhere_need_room_in_the_work_folder_with_previews()
-> TestResult {
    each_database("ops_07_room_fetched", async |db| {
        let installation = Installation::new(db)?;
        let database = installation.open().await?;
        large_stored_file(&database).await?;
        let copy = database.size_in_bytes().await?;
        let places = BackupPlaces {
            files: Arc::new(FetchedFiles(Arc::clone(&installation.places.files))),
            free_room: |_, _| Ok(FETCHED.room()),
            ..installation.places.clone()
        };
        // Room in the work folder for the copy and the file, but not for its preview too.
        FETCHED.set(DISK_KEPT_FREE_BYTES + LARGE + copy * 2, u64::MAX, false);
        let refused = no_room(&database, &places, installation.form).await?;
        assert!(refused.folder.starts_with(&installation.places.work));
        assert!(refused.needed > DISK_KEPT_FREE_BYTES + LARGE * 2);
        FETCHED.set(DISK_KEPT_FREE_BYTES + LARGE * 2 + copy * 2, u64::MAX, false);
        database
            .create_backup(&places, installation.form, Purpose::Regular, at(11))
            .await?;
        database.close().await;
        Ok(())
    })
    .await
}

#[test]
fn ops_07_a_partial_file_takes_no_name_that_a_backup_has() -> TestResult {
    let folder = tempfile::tempdir()?;
    let moment = at(10);
    let taken = BackupName::new(Purpose::Regular, moment, VERSION);
    std::fs::write(folder.path().join(taken.to_string()), b"a backup")?;
    let (partial, _held) = new_partial(folder.path(), Purpose::Regular, moment)?;
    let earlier = BackupName::new(Purpose::Regular, at(9), VERSION);
    assert_eq!(
        partial,
        partial_of(&folder.path().join(earlier.to_string()))
    );
    Ok(())
}

#[test]
fn ops_07_a_partial_file_whose_hold_a_cleanup_took_goes_and_the_name_is_passed_over() -> TestResult
{
    /// The file the cleanup holds for the moment.
    static CLEANUP: std::sync::Mutex<Option<std::fs::File>> = std::sync::Mutex::new(None);
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("made");
    // Between the making of the file and its hold, the cleanup of another backup opens it to see
    // whether it is held, and holds it for that moment.
    let new = NewPrivateFile {
        then: |path| {
            let looking = std::fs::File::open(path).unwrap();
            looking.try_lock().unwrap();
            *CLEANUP.lock().unwrap() = Some(looking);
        },
        ..archive::private_new()
    };
    let refused = held_new(&path, &new)
        .err()
        .ok_or("a file the cleanup held was taken")?;
    assert_eq!(refused.kind(), std::io::ErrorKind::AlreadyExists);
    drop(CLEANUP.lock().map_err(|_| "the cleanup panicked")?.take());
    assert!(!path.exists(), "the file it made stays behind");
    Ok(())
}

#[test]
fn ops_07_a_partial_file_made_just_now_is_not_cleared_away_before_it_is_held() -> TestResult {
    let folder = tempfile::tempdir()?;
    let name = BackupName::new(Purpose::Regular, at(10), VERSION).to_string();
    let made = partial_of(&folder.path().join(name));
    // Made by a backup that has not taken its hold yet, when the cleanup of another one runs.
    drop(archive::create_private(&made)?);
    remove_partials(folder.path());
    remove_leftovers(folder.path());
    assert!(made.exists());
    Ok(())
}

/// Sets the time of the last change of `path` to `age` ago.
fn aged(path: &Path, age: std::time::Duration) -> std::io::Result<()> {
    std::fs::File::options()
        .write(true)
        .open(path)?
        .set_modified(std::time::SystemTime::now() - age)
}

#[test]
fn ops_07_a_partial_file_is_cleared_away_when_nobody_holds_it_for_a_while() -> TestResult {
    let folder = tempfile::tempdir()?;
    let name = |second| BackupName::new(Purpose::Regular, at(second), VERSION).to_string();
    // Let go a while ago: a program that was killed left it.
    let left = partial_of(&folder.path().join(name(10)));
    std::fs::write(&left, b"half a backup")?;
    aged(&left, PARTIAL_GRACE * 2)?;
    // Held by a backup that writes it, and by the copy of a drive without links, however old.
    let (written, _writing) = new_partial(folder.path(), Purpose::Regular, at(20))?;
    let staged = folder.path().join("staged");
    std::fs::write(&staged, b"a whole backup")?;
    let copy = partial_of(&folder.path().join(name(30)));
    let _copying = copy_whole(&staged, &copy, &archive::private_new())?;
    for path in [&written, &copy] {
        aged(path, LEFTOVER_AFTER * 2)?;
    }
    remove_leftovers(folder.path());
    assert!(!left.exists());
    assert!(written.exists() && copy.exists());
    std::fs::write(&left, b"half a backup")?;
    aged(&left, PARTIAL_GRACE * 2)?;
    remove_partials(folder.path());
    assert!(!left.exists());
    assert!(written.exists() && copy.exists());
    Ok(())
}

#[tokio::test]
async fn ops_07_a_backup_of_the_server_without_room_says_why_in_the_words_of_the_command_line()
-> TestResult {
    use bb_app::backups::BackupFiles as _;

    each_database("ops_07_no_room_server", async |db| {
        let installation = Installation::new(db)?;
        let database = installation.open().await?;
        let places = BackupPlaces {
            free_room: |_, _| {
                Ok(DiskRoom {
                    work: 0,
                    folder: 0,
                    one_disk: true,
                })
            },
            ..installation.places.clone()
        };
        let expected = no_room(&database, &places, installation.form).await?;
        let named = installation.places.folder.clone();
        let backups = FolderBackups::new(
            database.clone(),
            places,
            Arc::new(move |_| Ok(named.clone())),
            Arc::new(|_| Ok(())),
        );
        let refused = backups
            .create(None, installation.form, Purpose::Regular, at(11), None)
            .await
            .err()
            .ok_or("a backup without room was made")?;
        // The size of a PostgreSQL database moves a little between two asks: the folder is the
        // same, and the words are those of the refusal the port carries.
        let carried = refused
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<NoRoomForBackup>())
            .ok_or("the refusal lost its reason")?;
        assert_eq!(carried.folder, expected.folder);
        assert_eq!(refused.to_string(), carried.message().render());
        database.close().await;
        Ok(())
    })
    .await
}

#[test]
fn ops_07_a_held_file_is_always_made_new() -> TestResult {
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("there");
    std::fs::write(&path, b"somebody else's")?;
    // Options that would open a file that is there: the hold makes it new all the same.
    let mut options = std::fs::OpenOptions::new();
    options.create(true).truncate(false);
    let opened = held_new(
        &path,
        &NewPrivateFile {
            options,
            then: |_| {},
        },
    );
    assert_eq!(
        opened.err().map(|error| error.kind()),
        Some(std::io::ErrorKind::AlreadyExists)
    );
    assert_eq!(std::fs::read(&path)?, b"somebody else's");
    Ok(())
}
