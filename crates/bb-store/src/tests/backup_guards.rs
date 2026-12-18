//! What guards a backup while it is made (SEC-20, OPS-07): the room on the disk of its work
//! folder, the master keys a rotation would retire while it copies, and the `.partial` file it is
//! written into.

use bb_core::files::DISK_KEPT_FREE_BYTES;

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

#[tokio::test]
async fn sec_20_a_key_made_while_a_backup_copies_is_named_after_the_copy() -> TestResult {
    each_database("sec_20_named_after_the_copy", async |db| {
        let installation = Installation::new(db)?;
        let database = installation.open().await?;
        database
            .put_secret(&installation.keys(), &mail(), b"hunter2-mail", at(2))
            .await?;
        let hook = rotating_at(&database, &installation.keys(), &[Moment::Before]);
        let backup = DURING_COPY
            .scope(
                hook,
                installation.back_up(&database, Purpose::Regular, at(10)),
            )
            .await?;
        // The copy holds the secret wrapped by the second key, which only the listing after the
        // copy names: a rotation after the backup keeps it.
        assert_eq!(
            installation.keys().kept_for_backups()?,
            installation.keys().ids()?
        );
        database
            .rotate_master_key(&installation.keys(), at(12))
            .await?;
        assert!(key_names(&installation)?.contains(&"k2".to_owned()));
        database.close().await;
        restores_the_secret(&installation, &backup.path).await
    })
    .await
}

#[tokio::test]
async fn ops_07_a_backup_without_room_for_its_copies_is_refused_before_it_copies() -> TestResult {
    each_database("ops_07_no_room", async |db| {
        let installation = Installation::new(db)?;
        let database = installation.open().await?;
        stored_file(&installation, &database).await?;
        // Room for the copies, but not for them and the room that is always kept free.
        let cramped = BackupPlaces {
            free_room: |_| Ok(DISK_KEPT_FREE_BYTES + 1),
            ..installation.places.clone()
        };
        let refused = database
            .create_backup(&cramped, installation.form, Purpose::Regular, at(10))
            .await
            .err()
            .ok_or("a backup without room was made")?;
        let StoreError::BackupNoRoom { needed, folder } = refused else {
            return Err(format!("another refusal: {refused}").into());
        };
        assert!(
            needed > DISK_KEPT_FREE_BYTES + 36,
            "the database and the file: {needed}"
        );
        assert!(folder.starts_with(&installation.places.work));
        // Nothing was written: no backup, no copy, no work folder.
        let left: Vec<_> = std::fs::read_dir(&installation.places.folder)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<Result<_, _>>()?;
        assert!(left.is_empty(), "{left:?}");
        // With room enough it is made.
        let roomy = BackupPlaces {
            free_room: |_| Ok(u64::MAX),
            ..cramped
        };
        database
            .create_backup(&roomy, installation.form, Purpose::Regular, at(11))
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
fn ops_07_a_file_somebody_else_holds_counts_as_a_taken_name() -> TestResult {
    let folder = tempfile::tempdir()?;
    let path = folder.path().join("held");
    let theirs = archive::create_private(&path)?;
    theirs.lock()?;
    let refused = held_new(&path, |path| {
        std::fs::OpenOptions::new().write(true).open(path)
    })
    .err()
    .ok_or("a file somebody holds was taken")?;
    assert_eq!(refused.kind(), std::io::ErrorKind::AlreadyExists);
    Ok(())
}

#[test]
fn ops_07_a_partial_file_is_cleared_away_by_its_hold_alone() -> TestResult {
    let folder = tempfile::tempdir()?;
    let name = |second| BackupName::new(Purpose::Regular, at(second), VERSION).to_string();
    // Just written and let go: a program that was killed left it, however new it is.
    let left = partial_of(&folder.path().join(name(10)));
    std::fs::write(&left, b"half a backup")?;
    // Held by a backup that writes it, and by the copy of a drive without links, however old.
    let (written, _writing) = new_partial(folder.path(), Purpose::Regular, at(20))?;
    let staged = folder.path().join("staged");
    std::fs::write(&staged, b"a whole backup")?;
    let copy = partial_of(&folder.path().join(name(30)));
    let _copying = copy_whole(&staged, &copy, &archive::create_private)?;
    let old = std::time::SystemTime::now() - LEFTOVER_AFTER * 2;
    for path in [&written, &copy] {
        std::fs::File::options()
            .write(true)
            .open(path)?
            .set_modified(old)?;
    }
    remove_leftovers(folder.path());
    assert!(!left.exists());
    assert!(written.exists() && copy.exists());
    std::fs::write(&left, b"half a backup")?;
    remove_partials(folder.path());
    assert!(!left.exists());
    assert!(written.exists() && copy.exists());
    Ok(())
}
