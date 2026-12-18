//! The encryption of a backup (SEC-20): what is written reads back, and a piece that was changed,
//! moved, doubled, left out or cut off is refused, as is a changed open head.

use bb_core::backup::DatabaseKind;
use bb_core::backup::manifest::{BackupProblem, FORMAT, Manifest};
use bb_core::backup::member::{self, MemberName};

use super::*;
use crate::backup::archive::{self, Source};

/// More than three pieces, so there is a first, a middle and a last one.
const CONTENT: usize = 3 * PIECE + 100;

/// The bytes of a whole piece in the file.
const IN_FILE: usize = PIECE + TAG;

fn keys(folder: &Path) -> KeyRing {
    KeyRing::open_or_create(&folder.join("keys")).unwrap()
}

/// An encrypted backup in `folder`, with the number of bytes before its first piece.
fn written(folder: &Path, keys: &KeyRing) -> (Vec<u8>, usize) {
    let database = folder.join("db");
    std::fs::write(&database, vec![b'r'; CONTENT]).unwrap();
    let sources = [Source {
        name: MemberName::parse(member::DATABASE_SQLITE).unwrap(),
        path: database,
        measured: None,
    }];
    let mut manifest = Manifest {
        format: FORMAT,
        version: "0.8.0".to_owned(),
        database: DatabaseKind::Sqlite,
        moment: Timestamp::from_second(1_767_225_600).unwrap(),
        migrations: Vec::new(),
        security_log_head: None,
        keys: Vec::new(),
        needed_keys: None,
        members: Vec::new(),
    };
    let target = folder.join("whole.backup");
    let master = keys.keep_for_backup(&[], None).unwrap();
    archive::write(&target, &mut manifest, &sources, keys, Some(&master)).unwrap();
    let bytes = std::fs::read(&target).unwrap();
    let length = bytes[MAGIC.len()..][..size_of::<u32>()].try_into().unwrap();
    let start =
        MAGIC.len() + size_of::<u32>() + usize::try_from(u32::from_be_bytes(length)).unwrap();
    (bytes, start)
}

/// Reads the backup of these bytes as a restore does.
fn read(folder: &Path, bytes: &[u8], keys: &KeyRing) -> Result<Manifest, StoreError> {
    let file = folder.join("read.backup");
    std::fs::write(&file, bytes).unwrap();
    let into = folder.join("into");
    let _ = std::fs::remove_dir_all(&into);
    std::fs::create_dir(&into).unwrap();
    archive::read(&file, &into, keys)
}

#[test]
fn sec_20_an_encrypted_backup_reads_back_and_shows_nothing_but_its_head() {
    let folder = tempfile::tempdir().unwrap();
    let keys = keys(folder.path());
    let (bytes, start) = written(folder.path(), &keys);
    let manifest = read(folder.path(), &bytes, &keys).unwrap();
    assert_eq!(manifest.members.len(), 1);
    let back = std::fs::read(folder.path().join("into").join(member::DATABASE_SQLITE)).unwrap();
    assert_eq!(back, vec![b'r'; CONTENT]);
    let shown = |text: &[u8]| bytes.windows(text.len()).any(|window| window == text);
    assert!(!shown(b"rrrrrrrr") && !shown(b"manifest.json") && !shown(b"ustar"));
    // The master key and the key of the backup are not in it; the head names only the ID.
    let master = keys.newest().unwrap();
    assert!(!shown(master.bytes()) && !shown(hex::encode(master.bytes()).as_bytes()));
    let head = Head::read(&bytes[MAGIC.len() + size_of::<u32>()..start]).unwrap();
    assert_eq!((head.key.as_str(), head.version.as_str()), ("k1", "0.8.0"));
    assert_eq!(
        key_needed(&folder.path().join("whole.backup")).unwrap(),
        Some(master.id().clone())
    );
    // Two backups of the same content have nothing in common but the fixed start.
    let (again, _) = written_again(folder.path(), &keys);
    assert_ne!(bytes[start..start + 64], again[start..start + 64]);
}

fn written_again(folder: &Path, keys: &KeyRing) -> (Vec<u8>, usize) {
    std::fs::remove_file(folder.join("whole.backup")).unwrap();
    written(folder, keys)
}

#[test]
fn sec_20_a_changed_moved_or_missing_piece_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let keys = keys(folder.path());
    let (whole, start) = written(folder.path(), &keys);
    let pieces: Vec<&[u8]> = whole[start..].chunks(IN_FILE).collect();
    assert!(pieces.len() >= 4, "{} pieces", pieces.len());
    let last = pieces.len() - 1;
    let of = |order: &[usize]| {
        let mut bytes = whole[..start].to_vec();
        for piece in order {
            bytes.extend_from_slice(pieces[*piece]);
        }
        bytes
    };
    let all: Vec<usize> = (0..=last).collect();
    assert!(read(folder.path(), &of(&all), &keys).is_ok());

    let mut cases: Vec<(String, Vec<u8>)> = Vec::new();
    for piece in &all {
        for at in [0, pieces[*piece].len() - 1] {
            let mut bytes = whole.clone();
            bytes[start + piece * IN_FILE + at] ^= 1;
            cases.push((format!("byte {at} of piece {piece} changed"), bytes));
        }
        let without: Vec<usize> = all.iter().copied().filter(|one| one != piece).collect();
        cases.push((format!("piece {piece} missing"), of(&without)));
        let mut doubled = all.clone();
        doubled.insert(*piece, *piece);
        cases.push((format!("piece {piece} doubled"), of(&doubled)));
    }
    let mut moved = all.clone();
    moved.swap(1, 2);
    cases.push(("two pieces moved".to_owned(), of(&moved)));
    cases.push(("no piece at all".to_owned(), of(&[])));
    cases.push(("only the last piece".to_owned(), of(&[last])));
    cases.push((
        "cut off inside a piece".to_owned(),
        whole[..whole.len() - 1].to_vec(),
    ));
    cases.push((
        "something behind the end".to_owned(),
        [&whole[..], b"x"].concat(),
    ));
    for (what, bytes) in cases {
        let result = read(folder.path(), &bytes, &keys);
        assert!(
            matches!(result, Err(StoreError::BackupRefused(_))),
            "{what}: {result:?}"
        );
    }
}

#[test]
fn sec_20_a_changed_head_opens_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let keys = keys(folder.path());
    let (whole, start) = written(folder.path(), &keys);
    // Every byte of the open head is bound to every piece, or the head cannot be read.
    for at in 0..start {
        let mut bytes = whole.clone();
        bytes[at] ^= 1;
        let result = read(folder.path(), &bytes, &keys);
        assert!(
            matches!(
                result,
                Err(StoreError::BackupRefused(_) | StoreError::BackupKeyMissing(_))
            ),
            "byte {at}: {result:?}"
        );
    }
    // A length over the limit is refused before that much is read.
    let mut long = MAGIC.to_vec();
    long.extend_from_slice(&u32::MAX.to_be_bytes());
    assert!(matches!(
        read(folder.path(), &long, &keys),
        Err(StoreError::BackupRefused(BackupProblem::Unreadable))
    ));
}

#[test]
fn sec_20_a_backup_that_stopped_before_its_last_piece_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let keys = keys(folder.path());
    let master = keys.keep_for_backup(&[], None).unwrap();
    let file = folder.path().join("stopped.backup");
    let mut writer = Encrypting::new(
        File::create_new(&file).unwrap(),
        &master,
        "0.8.0",
        Timestamp::UNIX_EPOCH,
    )
    .unwrap();
    // Two whole pieces are on the disk; the program is killed before `finish`.
    writer.write_all(&vec![b'r'; 2 * PIECE + 1]).unwrap();
    drop(writer);
    let mut reader = open_archive(&file, &keys).unwrap();
    let mut read = Vec::new();
    assert!(reader.read_to_end(&mut read).is_err());
    // A refusal is never taken for the end, however often the reader is asked again.
    assert!(reader.read(&mut [0; 8]).is_err());
}

#[test]
fn sec_20_another_key_of_the_same_id_is_the_missing_key() {
    let folder = tempfile::tempdir().unwrap();
    let mine = keys(folder.path());
    let (bytes, _) = written(folder.path(), &mine);
    let elsewhere = tempfile::tempdir().unwrap();
    let result = read(folder.path(), &bytes, &keys(elsewhere.path()));
    assert!(
        matches!(&result, Err(StoreError::BackupKeyMissing(id)) if id.as_str() == "k1"),
        "{result:?}"
    );
}
