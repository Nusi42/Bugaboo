//! Which master keys wrapped a backup, and so are kept (SEC-20): through rotations, with the list
//! missing, and until a person drops one.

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
    assert_eq!(ring.key_for_backup().unwrap().id(), &id(1));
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
    ring.key_for_backup().unwrap();
    assert_eq!(ring.kept_for_backups().unwrap(), [id(1), id(2), id(3)]);
}

#[test]
fn sec_20_a_key_dropped_while_a_backup_is_made_stops_the_backup() {
    let (_folder, ring) = ring();
    let key = ring.key_for_backup().unwrap();
    ring.add_key().unwrap();
    assert!(ring.while_kept(key.id(), || Ok(())).is_ok());
    assert!(matches!(
        ring.drop_old(&id(2)),
        Err(StoreError::Secret(SecretProblem::KeyInUse))
    ));
    ring.drop_old(key.id()).unwrap();
    assert_eq!(ring.ids().unwrap(), [id(2)]);
    let placed = ring.while_kept(key.id(), || -> Result<(), StoreError> {
        panic!("a backup nobody can open is never put in its place")
    });
    assert!(matches!(placed, Err(StoreError::BackupKeyMissing(gone)) if gone == id(1)));
}

#[test]
fn sec_20_a_damaged_list_stops_a_rotation_instead_of_dropping_a_key() {
    let (folder, ring) = ring();
    ring.key_for_backup().unwrap();
    ring.add_key().unwrap();
    std::fs::write(folder.path().join(KEYS_OF_BACKUPS_FILE), "k1 and more\n").unwrap();
    assert!(ring.retire_unused(&[]).is_err());
    assert_eq!(ring.ids().unwrap(), [id(1), id(2)]);
}
