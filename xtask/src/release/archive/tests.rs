use super::*;
use crate::release::folder::{LINUX, PLATFORMS};

/// Writes the zip for `platform` of the release `0.6.1` with small stand-ins into `folder`.
fn zip_in(folder: &Path, platform: Platform) -> std::path::PathBuf {
    let path = folder.join(format!("{}.zip", platform.word));
    write(&path, "0.6.1", platform, b"the program", b"the notices").unwrap();
    path
}

#[test]
fn sec_18_a_zip_holds_the_program_the_notices_and_the_text_in_one_folder() {
    let folder = tempfile::tempdir().unwrap();
    for platform in PLATFORMS {
        let path = zip_in(folder.path(), platform);
        let found = read(&path).unwrap();
        let paths: Vec<&str> = found.iter().map(|entry| entry.path.as_str()).collect();
        let program = format!("bugaboo-0.6.1/{}", platform.program_file());
        assert_eq!(
            paths,
            [
                program.as_str(),
                "bugaboo-0.6.1/README.txt",
                "bugaboo-0.6.1/notices.txt"
            ]
        );
        assert_eq!(found[0].bytes, b"the program");
        assert_eq!(found[2].bytes, b"the notices");
        assert_eq!(
            String::from_utf8(found[1].bytes.clone()).unwrap(),
            readme("0.6.1", platform)
        );
        // The program may be run; the texts are read.
        assert_eq!(found[0].mode, Some(0o755));
        assert_eq!(found[1].mode, Some(0o644));
        assert_eq!(problems(&path, "0.6.1", platform), Vec::<String>::new());
        assert_eq!(
            part_of(&path, "0.6.1", platform, Part::Program).unwrap(),
            b"the program"
        );
    }
}

#[test]
fn sec_18_a_zip_is_the_same_bytes_for_the_same_files() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let one = fs::read(zip_in(first.path(), LINUX)).unwrap();
    let other = fs::read(zip_in(second.path(), LINUX)).unwrap();
    assert_eq!(one, other);
    // Every entry carries the day of the release, not the day it was written.
    let found = read(&first.path().join("linux-x64.zip")).unwrap();
    for entry in found {
        let time = entry.time.unwrap();
        assert_eq!(
            (time.year(), time.month(), time.day()),
            (
                u16::try_from(RELEASE_DATE.year()).unwrap(),
                u8::try_from(RELEASE_DATE.month()).unwrap(),
                u8::try_from(RELEASE_DATE.day()).unwrap()
            ),
            "{}",
            entry.path
        );
    }
}

#[test]
fn sec_18_a_zip_with_other_entries_or_rights_is_named() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("bugaboo-0.6.1-linux-x64.zip");
    let write_zip = |entries: &[(&str, u32)]| {
        let mut writer = ZipWriter::new(fs::File::create(&path).unwrap());
        for (name, mode) in entries {
            let options = SimpleFileOptions::default()
                .last_modified_time(release_time().unwrap())
                .system(System::Unix)
                .unix_permissions(*mode);
            writer.start_file(*name, options).unwrap();
            writer.write_all(b"x").unwrap();
        }
        writer.finish().unwrap();
    };
    let wanted = entries("0.6.1", LINUX);
    // One more entry.
    let mut more: Vec<(&str, u32)> = wanted
        .iter()
        .map(|entry| (entry.path.as_str(), entry.mode))
        .collect();
    more.push(("bugaboo-0.6.1/extra.txt", 0o644));
    write_zip(&more);
    let found = problems(&path, "0.6.1", LINUX);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("extra.txt"), "{found:?}");
    // A program that may not be run.
    let mut plain = more[..3].to_vec();
    plain[0].1 = 0o644;
    write_zip(&plain);
    assert_eq!(
        problems(&path, "0.6.1", LINUX),
        [format!(
            "bugaboo-0.6.1-linux-x64.zip: {} has the rights 644, not 755.",
            wanted[0].path
        )]
    );
    // Not a zip at all.
    fs::write(&path, "not a zip").unwrap();
    assert!(problems(&path, "0.6.1", LINUX)[0].contains("cannot be read"));
}

#[test]
fn sec_18_the_text_in_the_zip_says_how_to_start_and_where_the_setup_code_is() {
    for platform in PLATFORMS {
        let text = readme("0.6.1", platform);
        let program = format!("{}{}", platform.here, platform.program_file());
        assert!(text.contains(&format!("{program} setup")), "{text}");
        assert!(text.contains(&format!("{program} serve")), "{text}");
        assert!(text.contains("\"Setup is open\""), "{text}");
        assert!(text.contains(SETUP_CODE_FILE), "{text}");
        assert!(text.contains("service"), "{text}");
        assert!(text.contains(platform.system), "{text}");
    }
}
