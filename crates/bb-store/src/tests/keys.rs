//! The key files: made once, read again, rotated and refused when damaged (SEC-16).

use super::*;

fn id(number: u64) -> TechnicalName {
    key_id(number).unwrap()
}

#[test]
fn the_first_start_makes_both_files_and_the_next_start_reads_them() {
    let folder = tempfile::tempdir().unwrap();
    let first = KeyRing::open_or_create(folder.path()).unwrap();
    assert_eq!(first.ids().unwrap(), [id(1)]);
    let again = KeyRing::open(folder.path(), OpenMode::ExistingOnly).unwrap();
    assert_eq!(
        again.newest().unwrap().bytes(),
        first.newest().unwrap().bytes()
    );
    let probe: &[u8] = b"probe";
    assert_eq!(
        again.log_key().sign(&[probe]).unwrap(),
        first.log_key().sign(&[probe]).unwrap()
    );
    let text = fs::read_to_string(folder.path().join(MASTER_KEY_FILE)).unwrap();
    assert!(
        text.starts_with("k1 ") && text.len() == 3 + 64 + 1,
        "{} bytes",
        text.len()
    );
    assert_eq!(
        fs::read_to_string(folder.path().join(LOG_FILE))
            .unwrap()
            .len(),
        65
    );
}

#[test]
fn sec_16_missing_key_files_are_not_made_again_unless_it_is_the_first_start() {
    let folder = tempfile::tempdir().unwrap();
    assert!(matches!(
        KeyRing::open(folder.path(), OpenMode::ExistingOnly),
        Err(StoreError::KeysMissing)
    ));
    KeyRing::open(folder.path(), OpenMode::CreateMissing).unwrap();
    fs::remove_file(folder.path().join(LOG_FILE)).unwrap();
    assert!(matches!(
        KeyRing::open(folder.path(), OpenMode::ExistingOnly),
        Err(StoreError::KeysMissing)
    ));
    assert!(!folder.path().join(LOG_FILE).exists(), "nothing was made");
}

#[test]
fn a_key_file_that_is_still_being_written_is_waited_for() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().to_owned();
    let first = KeyRing::open_or_create(&path).unwrap();
    let expected = *first.newest().unwrap().bytes();
    // The writer made the file but has not written it yet.
    let master = path.join(MASTER_KEY_FILE);
    let content = fs::read(&master).unwrap();
    fs::write(&master, "").unwrap();
    let written = master.clone();
    let writer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        fs::write(&written, content).unwrap();
    });
    // A patience of its own: a computer that is busy may run the writer late, which is not
    // what the test is about.
    let text = wait_for_within(&master, Duration::from_mins(1)).unwrap();
    writer.join().unwrap();
    let keys = parse_master(&text).unwrap();
    assert_eq!(*keys[0].bytes(), expected);
}

#[test]
fn two_starts_at_the_same_moment_end_with_the_same_keys() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().to_owned();
    let handles: Vec<_> = (0..4)
        .map(|_| {
            let path = path.clone();
            std::thread::spawn(move || {
                let ring = KeyRing::open_or_create(&path).unwrap();
                let key = ring.newest().unwrap();
                (*key.bytes(), ring.log_key().sign(&[b"x"]).unwrap())
            })
        })
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(results.windows(2).all(|pair| pair[0] == pair[1]));
}

#[test]
fn adding_a_key_keeps_the_old_one_and_retiring_drops_unused_old_ones() {
    let folder = tempfile::tempdir().unwrap();
    let ring = KeyRing::open_or_create(folder.path()).unwrap();
    ring.add_key().unwrap();
    ring.add_key().unwrap();
    assert_eq!(ring.ids().unwrap(), [id(1), id(2), id(3)]);
    assert_eq!(
        KeyRing::open_or_create(folder.path())
            .unwrap()
            .ids()
            .unwrap()
            .len(),
        3
    );
    ring.retire_unused(&[id(1)]).unwrap();
    assert_eq!(
        ring.ids().unwrap(),
        [id(1), id(3)],
        "the newest key is never retired"
    );
}

#[test]
fn a_ring_notices_when_another_process_rotated_the_keys() {
    let folder = tempfile::tempdir().unwrap();
    let server = KeyRing::open_or_create(folder.path()).unwrap();
    let command_line = KeyRing::open_or_create(folder.path()).unwrap();
    command_line.add_key().unwrap();
    command_line.retire_unused(&[]).unwrap();
    // The server never restarted, but it no longer encrypts with the retired key.
    assert_eq!(server.newest().unwrap().id(), &id(2));
    assert_eq!(server.ids().unwrap(), [id(2)]);
    assert!(server.get(&id(1)).unwrap().is_none());
}

#[test]
fn bad_example_a_damaged_key_file_is_refused() {
    let zeros = "0".repeat(64);
    let ones = "1".repeat(64);
    for text in [
        String::new(),
        "k1\n".to_owned(),
        "k1 abcd\n".to_owned(),
        format!("K1 {zeros}\n"),
        format!("k1 {zeros}\nk1 {ones}\n"),
        format!("k1 {}\n", "zz".repeat(32)),
    ] {
        assert!(parse_master(&text).is_err(), "{text}");
    }
    assert!(parse_master(&format!("k1 {}\n", "ab".repeat(32))).is_ok());
    assert!(parse_log("abcd\n").is_err());
}

#[test]
fn keys_never_show_in_debug_output() {
    let folder = tempfile::tempdir().unwrap();
    let ring = KeyRing::open_or_create(folder.path()).unwrap();
    let key = ring.newest().unwrap();
    let shown = format!("{ring:?} {key:?} {:?}", ring.log_key());
    let hex = to_hex(key.bytes());
    assert!(!shown.contains(hex.as_str()));
    assert!(shown.contains("<hidden>"));
}

#[test]
fn the_signing_key_signs_and_checks_in_a_way_that_depends_on_every_byte() {
    let key = SigningKey::generate().unwrap();
    let signature = key.sign(&[b"a", b"bc"]).unwrap();
    assert!(key.verify(&[b"abc"], &signature));
    assert!(!key.verify(&[b"xyz"], &signature));
    assert!(
        !SigningKey::generate()
            .unwrap()
            .verify(&[b"abc"], &signature)
    );
}

#[cfg(unix)]
#[test]
fn bad_example_a_key_file_others_can_read_is_refused() {
    use std::os::unix::fs::PermissionsExt as _;
    let folder = tempfile::tempdir().unwrap();
    KeyRing::open_or_create(folder.path()).unwrap();
    for name in [MASTER_KEY_FILE, LOG_FILE] {
        let path = folder.path().join(name);
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(KeyRing::open_or_create(folder.path()).is_err());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    }
}
