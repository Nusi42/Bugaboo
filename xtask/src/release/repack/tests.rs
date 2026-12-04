use bb_core::release::checksum_line;
use minisign::{KeyPair, SecretKey};

use super::*;
use crate::release::{this_repository, to_text};

/// A key pair made for the test, and the list of keys that holds its public key.
fn test_key() -> (SecretKey, [ReleaseKey; 1]) {
    let pair = KeyPair::generate_unencrypted_keypair().unwrap();
    let keys = [ReleaseKey {
        name: "release",
        public: pair.pk.to_base64().leak(),
    }];
    (pair.sk, keys)
}

/// The two layouts a release was published with.
#[derive(Clone, Copy)]
enum Layout {
    /// 0.6.0: a signature for each file, the SPDX file, a separate VEX file and the notes.
    SignaturePerFile,
    /// 0.6.1: six files, one signature, the VEX statements in the parts list.
    SixFiles,
}

/// A folder of the release `release` as `layout` published it, its `SHA256SUMS` signed with `key`.
fn published(release: &str, layout: Layout, key: &SecretKey) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    let files = this_repository();
    let mut listed = String::new();
    let mut write = |name: String, text: &str| {
        fs::write(folder.path().join(&name), text).unwrap();
        let sum = bb_core::hex::encode(&Sha256::digest(text.as_bytes()));
        listed.push_str(&checksum_line(&sum, &name));
    };
    for platform in PLATFORMS {
        let name = folder::program_name(release, platform);
        write(name.clone(), &format!("the program {name}"));
    }
    write(folder::notices_name(release), "the notices");
    match layout {
        Layout::SignaturePerFile => {
            write(
                formats::cyclonedx_name(release),
                &to_text(&formats::cyclonedx(&files.list)),
            );
            let old_vex = serde_json::json!({
                "bomFormat": "CycloneDX",
                "vulnerabilities": files.cyclonedx["vulnerabilities"].clone(),
            });
            write(
                about::release_name(release, about::VEX_END),
                &to_text(&old_vex),
            );
            write(about::release_name(release, about::SPDX_END), "{}");
        }
        Layout::SixFiles => write(formats::cyclonedx_name(release), &to_text(&files.cyclonedx)),
    }
    sign_list(folder.path(), &listed, release, key);
    if matches!(layout, Layout::SignaturePerFile) {
        fs::write(folder.path().join(folder::notes_name(release)), "# notes").unwrap();
        for platform in PLATFORMS {
            let name = signature_name(&folder::program_name(release, platform));
            fs::write(folder.path().join(name), "old signature").unwrap();
        }
    }
    folder
}

/// Writes `listed` as `SHA256SUMS` into `folder`, signed with `key` as the list of `release`.
fn sign_list(folder: &Path, listed: &str, release: &str, key: &SecretKey) {
    fs::write(folder.join(CHECKSUMS_FILE), listed).unwrap();
    let signature = minisign::sign(
        None,
        key,
        listed.as_bytes(),
        Some(&folder::trusted_comment(CHECKSUMS_FILE, release)),
        None,
    )
    .unwrap();
    fs::write(
        folder.join(signature_name(CHECKSUMS_FILE)),
        signature.into_string(),
    )
    .unwrap();
}

/// The names of the files in `folder`, sorted.
fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn sec_18_a_release_of_an_earlier_layout_repacks_into_the_five_files() {
    for layout in [Layout::SignaturePerFile, Layout::SixFiles] {
        let (key, keys) = test_key();
        let from = published("0.6.0", layout, &key);
        let published_parts =
            fs::read_to_string(from.path().join(formats::cyclonedx_name("0.6.0"))).unwrap();
        let out = tempfile::tempdir().unwrap();
        let to = out.path().join("0.6.0");
        repack(from.path(), &to, "0.6.0", &keys).unwrap();
        let mut wanted = folder::payload("0.6.0");
        wanted.sort();
        assert_eq!(names_in(&to), wanted);
        // The statements are in the parts list, as `cargo xtask release` puts them; a parts list
        // that has them is taken as it is.
        let text = fs::read_to_string(to.join(formats::cyclonedx_name("0.6.0"))).unwrap();
        assert_eq!(text, to_text(&this_repository().cyclonedx));
        if matches!(layout, Layout::SixFiles) {
            assert_eq!(text, published_parts);
        }
        // The programs and the notices are in the zips as they are.
        for platform in PLATFORMS {
            let zip = to.join(folder::zip_name("0.6.0", platform));
            let program = folder::program_name("0.6.0", platform);
            assert_eq!(
                archive::part_of(&zip, "0.6.0", platform, Part::Program).unwrap(),
                fs::read(from.path().join(&program)).unwrap()
            );
            assert_eq!(
                archive::part_of(&zip, "0.6.0", platform, Part::Notices).unwrap(),
                b"the notices"
            );
        }
        refuse_other_programs(from.path(), &to, "0.6.0", &keys).unwrap();

        // Signed, it passes the check of a release folder.
        let (signer, signed_with) = test_key();
        assert!(!folder::problems(&to, "0.6.0", &signed_with).is_empty());
        super::super::sign::sign_folder(&to, "0.6.0", &signer).unwrap();
        assert_eq!(
            folder::problems(&to, "0.6.0", &signed_with),
            Vec::<String>::new()
        );
        // The published files are only read.
        assert!(from.path().join(CHECKSUMS_FILE).is_file());
        assert!(
            from.path()
                .join(folder::program_name("0.6.0", PLATFORMS[0]))
                .is_file()
        );
    }
}

#[test]
fn sec_18_repack_refuses_a_folder_without_the_signed_files_of_the_release() {
    let (key, keys) = test_key();
    let out = tempfile::tempdir().unwrap();
    let from = published("0.6.0", Layout::SixFiles, &key);
    // The files of another release.
    let refused = repack(from.path(), &out.path().join("0.6.1"), "0.6.1", &keys).unwrap_err();
    assert!(format!("{refused:#}").contains("0.6.1"), "{refused:#}");
    // A list signed with another key.
    let (_, others) = test_key();
    let refused = repack(from.path(), &out.path().join("0.6.0"), "0.6.0", &others).unwrap_err();
    assert!(refused.to_string().contains("not signed"), "{refused:#}");
    // A program changed after the list was signed.
    let program = folder::program_name("0.6.0", PLATFORMS[1]);
    fs::write(from.path().join(&program), "another program").unwrap();
    let refused = repack(from.path(), &out.path().join("0.6.0"), "0.6.0", &keys).unwrap_err();
    assert!(refused.to_string().contains(&program), "{refused:#}");
    // A program that is missing.
    fs::remove_file(from.path().join(&program)).unwrap();
    assert!(repack(from.path(), &out.path().join("0.6.0"), "0.6.0", &keys).is_err());
    assert!(!out.path().join("0.6.0").exists());
    // The release folder itself.
    let from = published("0.6.0", Layout::SixFiles, &key);
    assert!(repack(from.path(), from.path(), "0.6.0", &keys).is_err());
    assert!(from.path().join(CHECKSUMS_FILE).is_file());
}

#[test]
fn sec_18_a_repacked_folder_is_signed_only_with_the_programs_its_release_published() {
    let (key, keys) = test_key();
    let from = published("0.6.1", Layout::SixFiles, &key);
    let out = tempfile::tempdir().unwrap();
    let to = out.path().join("0.6.1");
    repack(from.path(), &to, "0.6.1", &keys).unwrap();
    refuse_other_programs(from.path(), &to, "0.6.1", &keys).unwrap();
    // A zip with another program in it is refused, naming the program.
    let linux = PLATFORMS[1];
    archive::write(
        &to.join(folder::zip_name("0.6.1", linux)),
        "0.6.1",
        linux,
        b"a program built elsewhere",
        b"the notices",
    )
    .unwrap();
    let refused = refuse_other_programs(from.path(), &to, "0.6.1", &keys).unwrap_err();
    assert!(
        refused
            .to_string()
            .contains(&folder::program_name("0.6.1", linux)),
        "{refused:#}"
    );
    // So is a published list signed with a key the program does not carry.
    let (_, others) = test_key();
    assert!(refuse_other_programs(from.path(), &to, "0.6.1", &others).is_err());
}

#[test]
fn sec_18_the_release_is_named_by_the_parts_list_it_published() {
    let (key, _) = test_key();
    for release in ["0.6.1", "0.6.1-test"] {
        let from = published(release, Layout::SixFiles, &key);
        assert_eq!(release_of(from.path(), "0.6.1").unwrap(), release);
        assert!(release_of(from.path(), "0.6.2").is_err());
    }
}
