//! Which master keys wrapped a backup, and so are kept (SEC-20): through rotations, with the list
//! missing, and until a person drops one.

use std::time::Duration;

use super::super::key_id;
use super::*;

fn id(number: u64) -> TechnicalName {
    key_id(number).unwrap()
}

fn ring() -> (tempfile::TempDir, KeyRing) {
    let folder = tempfile::tempdir().unwrap();
    let ring = KeyRing::open_or_create(folder.path()).unwrap();
    (folder, ring)
}

#[test]
fn sec_20_a_new_key_wrapped_no_backup_and_is_retired_when_unused() {
    let (_folder, ring) = ring();
    assert_eq!(ring.kept_for_backups().unwrap(), []);
    ring.add_key().unwrap();
    ring.retire_unused(&[]).unwrap();
    assert_eq!(ring.ids().unwrap(), [id(2)]);
}

#[test]
fn sec_20_a_key_that_wrapped_a_backup_stays_through_every_rotation() {
    let (folder, ring) = ring();
    assert_eq!(ring.keep_for_backup(&[], None).unwrap().id(), &id(1));
    for _ in 0..2 {
        ring.add_key().unwrap();
        ring.retire_unused(&[]).unwrap();
    }
    // The second key wrapped nothing and went; the first stays, for opening only.
    assert_eq!(ring.ids().unwrap(), [id(1), id(3)]);
    assert_eq!(ring.newest().unwrap().id(), &id(3));
    let again = KeyRing::open_or_create(folder.path()).unwrap();
    assert_eq!(again.kept_for_backups().unwrap(), [id(1)]);
}

#[test]
fn sec_20_without_the_list_every_key_counts_as_one_of_a_backup() {
    let (folder, ring) = ring();
    ring.add_key().unwrap();
    // What an older Bugaboo, or `bugaboo keys import`, leaves: key files and no list.
    std::fs::remove_file(folder.path().join(KEYS_OF_BACKUPS_FILE)).unwrap();
    assert_eq!(ring.kept_for_backups().unwrap(), [id(1), id(2)]);
    ring.add_key().unwrap();
    ring.retire_unused(&[]).unwrap();
    assert_eq!(ring.ids().unwrap(), [id(1), id(2), id(3)]);
    // The first backup writes the list, and forgets none of them.
    ring.keep_for_backup(&[], None).unwrap();
    assert_eq!(ring.kept_for_backups().unwrap(), [id(1), id(2), id(3)]);
}

#[test]
fn sec_20_a_key_dropped_while_a_backup_is_made_stops_the_backup() {
    let (_folder, ring) = ring();
    let key = ring.keep_for_backup(&[], None).unwrap();
    ring.add_key().unwrap();
    assert!(ring.while_kept(key.id(), || Ok(())).is_ok());
    assert!(matches!(
        ring.drop_old(&id(2), &ring.no_backup_running().unwrap()),
        Err(StoreError::Secret(SecretProblem::KeyInUse))
    ));
    ring.drop_old(key.id(), &ring.no_backup_running().unwrap())
        .unwrap();
    assert_eq!(ring.ids().unwrap(), [id(2)]);
    let placed = ring.while_kept(key.id(), || -> Result<(), StoreError> {
        panic!("a backup nobody can open is never put in its place")
    });
    assert!(matches!(placed, Err(StoreError::BackupKeyMissing(gone)) if gone == id(1)));
}

#[test]
fn sec_20_a_key_made_while_a_backup_copies_is_named_after_the_copy() {
    let (_folder, ring) = ring();
    ring.keep_for_backup(&[], None).unwrap();
    // Two rotations while the copy ran: the copy may hold secrets wrapped by either new key, and
    // no stored secret of the live database names the first of them any more.
    ring.add_key().unwrap();
    ring.add_key().unwrap();
    ring.keep_for_backup(&[], Some(&id(1))).unwrap();
    assert_eq!(ring.kept_for_backups().unwrap(), [id(1), id(2), id(3)]);
}

#[test]
fn sec_20_a_key_is_not_dropped_while_a_backup_is_made() {
    let (_folder, ring) = ring();
    ring.add_key().unwrap();
    let copying = ring.copying().unwrap();
    assert!(matches!(
        ring.no_backup_running(),
        Err(StoreError::BackupRunning)
    ));
    assert_eq!(ring.ids().unwrap(), [id(1), id(2)]);
    drop(copying);
    ring.drop_old(&id(1), &ring.no_backup_running().unwrap())
        .unwrap();
    assert_eq!(ring.ids().unwrap(), [id(2)]);
}

#[test]
fn sec_20_no_backup_starts_while_a_key_is_dropped() {
    let (_folder, ring) = ring();
    ring.add_key().unwrap();
    let no_backup = ring.no_backup_running().unwrap();
    let (started, starts) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let copying = ring.copying().unwrap();
            started.send(()).unwrap();
            drop(copying);
        });
        // The backup waits while the backups that need the key are looked for and it is dropped.
        assert!(starts.recv_timeout(Duration::from_millis(500)).is_err());
        ring.drop_old(&id(1), &no_backup).unwrap();
        drop(no_backup);
        starts.recv_timeout(Duration::from_secs(30)).unwrap();
    });
    assert_eq!(ring.ids().unwrap(), [id(2)]);
}

#[test]
fn sec_20_a_damaged_list_counts_as_a_missing_one_and_backups_go_on() {
    let (folder, ring) = ring();
    ring.keep_for_backup(&[], None).unwrap();
    ring.add_key().unwrap();
    let list = folder.path().join(KEYS_OF_BACKUPS_FILE);
    std::fs::write(&list, "k1 and more\n").unwrap();
    // Every key counts, so a rotation goes on and drops none.
    assert_eq!(ring.kept_for_backups().unwrap(), [id(1), id(2)]);
    ring.add_key().unwrap();
    ring.retire_unused(&[]).unwrap();
    assert_eq!(ring.ids().unwrap(), [id(1), id(2), id(3)]);
    // The list was written again, naming them all, and a backup goes on.
    assert_eq!(std::fs::read_to_string(&list).unwrap(), "k1\nk2\nk3\n");
    assert_eq!(ring.keep_for_backup(&[], None).unwrap().id(), &id(3));
    // Bytes that are not text at all are a damaged list too.
    std::fs::write(&list, [0xff, 0xfe]).unwrap();
    assert_eq!(ring.kept_for_backups().unwrap(), [id(1), id(2), id(3)]);
    ring.add_key().unwrap();
    ring.retire_unused(&[]).unwrap();
    assert_eq!(ring.ids().unwrap(), [id(1), id(2), id(3), id(4)]);
    assert_eq!(std::fs::read_to_string(&list).unwrap(), "k1\nk2\nk3\nk4\n");
    assert_eq!(ring.keep_for_backup(&[], None).unwrap().id(), &id(4));
}

#[test]
fn sec_20_the_keys_of_the_copied_secrets_are_named_with_the_newest() {
    let (_folder, ring) = ring();
    ring.add_key().unwrap();
    ring.retire_unused(&[id(1)]).unwrap();
    // The secrets still wrapped by the first key are in the copy: both keys are needed.
    assert_eq!(
        ring.keep_for_backup(&[id(1), id(9)], None).unwrap().id(),
        &id(2)
    );
    ring.add_key().unwrap();
    ring.retire_unused(&[]).unwrap();
    assert_eq!(ring.ids().unwrap(), [id(1), id(2), id(3)]);
    assert_eq!(ring.kept_for_backups().unwrap(), [id(1), id(2)]);
}

#[test]
fn sec_20_a_proof_of_another_folder_drops_no_key() {
    let (_elsewhere, other) = ring();
    let (_folder, ring) = ring();
    ring.add_key().unwrap();
    let theirs = other.no_backup_running().unwrap();
    assert!(ring.drop_old(&id(1), &theirs).is_err());
    assert_eq!(ring.ids().unwrap(), [id(1), id(2)]);
}
