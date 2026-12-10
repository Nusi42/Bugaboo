//! The tests of the private patterns: their files, the Git setting, the two engines and what a
//! finding says.

use super::*;
use words::{Listed, Reading};

/// The default files, read below a made-up home folder, without variables.
fn read_below(home: &Path) -> (PrivateWords, Reading) {
    PrivateWords::from_home(Some(home), |_: &str| None, &Listed::defaults())
}

/// The files that the Git setting names, read below a made-up home folder.
fn read_named(home: &Path, files: &[&str]) -> Reading {
    let listed = Listed {
        files: files.iter().map(|file| (*file).to_owned()).collect(),
        by_setting: true,
        emptied: files.is_empty(),
        ..Listed::defaults()
    };
    PrivateWords::from_home(Some(home), |_: &str| None, &listed).1
}

/// The path of a default file below a made-up home folder.
fn below(file: &str) -> String {
    file.trim_start_matches("~/").to_owned()
}

/// What the findings on a text say, in the order of the rules.
fn said_of(words: &PrivateWords, text: &str) -> Vec<String> {
    rules_in(text, words, PrivateWordRule::Applies)
        .into_iter()
        .map(|rule| rule.said(words))
        .collect()
}

#[test]
fn both_files_are_read_with_their_marks_and_a_missing_one_is_skipped() {
    let home = TempDir::new("private-patterns");
    // No file: nothing to say.
    let (words, Reading { problems, .. }) = read_below(home.path());
    assert!(problems.is_empty() && !has_word(&words, "zorblat"));
    // Only the shared file; a UTF-8 mark does not hide its first pattern.
    home.write(&below(COMMON), b"\xEF\xBB\xBFzorblat\n");
    let (words, Reading { problems, .. }) = read_below(home.path());
    assert!(problems.is_empty() && has_word(&words, "ZORBLAT"));
    // Both files, the second in UTF-16; the shared one is read first.
    let utf16: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain(
            "# own\r\nquuxtel\r\n"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        )
        .collect();
    home.write(&below(OWN), utf16);
    let (words, Reading { problems, .. }) = read_below(home.path());
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(
        said_of(&words, "zorblat and quuxtel"),
        [
            format!("has a private pattern ({COMMON}:1). Use a made-up name instead."),
            format!("has a private pattern ({OWN}:2). Use a made-up name instead."),
        ]
    );
}

#[test]
fn a_file_that_is_no_text_and_a_line_that_is_no_pattern_are_named_without_their_text() {
    let home = TempDir::new("private-patterns-broken");
    home.write(&below(COMMON), "zorblat\n(?:zorblat-open\n[quux\n");
    let (words, Reading { problems, .. }) = read_below(home.path());
    // The good line still counts.
    assert!(has_word(&words, "zorblat"));
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(
        problems[0].contains(&format!("`{COMMON}:2`")),
        "{problems:?}"
    );
    assert!(
        problems[1].contains(&format!("`{COMMON}:3`")),
        "{problems:?}"
    );
    for problem in &problems {
        assert!(
            !problem.contains("zorblat") && !problem.contains("quux"),
            "{problem}"
        );
    }
    // A file that is no text, and a folder in the place of a file.
    home.write(&below(COMMON), b"zorb\0lat\n");
    fs::create_dir_all(home.path().join(below(OWN))).unwrap();
    let (_, Reading { problems, .. }) = read_below(home.path());
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(
        problems[0].contains(COMMON) && problems[1].contains(OWN),
        "{problems:?}"
    );
    assert!(problems.iter().all(|problem| !problem.contains("zorb")));
}

#[test]
fn the_git_setting_names_other_files_and_shows_a_path_below_home_with_a_tilde() {
    let temp = TempDir::new("private-patterns-setting");
    assert!(temp.git(&["init", "--quiet"]));
    let home = temp.path().join("home");
    temp.write("home/one.txt", "zorblat\n");
    let two = temp.write("home/deep/two.txt", "# two\nquuxtel\n");
    let elsewhere = temp.write("elsewhere.txt", "frobnitz\n");
    let two = two.to_string_lossy().into_owned();
    let elsewhere = elsewhere.to_string_lossy().into_owned();
    // An empty value empties what wider settings gave, then three paths follow.
    for value in ["", "~/one.txt", &two, &elsewhere, "~/none.txt"] {
        assert!(temp.git(&["config", "--add", words::CONFIG_KEY, value]));
    }
    let repo = Repo::at(temp.path().to_path_buf());
    let listed = words::configured_files(&repo);
    assert!(listed.by_setting && listed.problems.is_empty());
    assert_eq!(
        listed.files,
        ["~/one.txt", two.as_str(), elsewhere.as_str(), "~/none.txt"]
    );
    let (words, reading) = PrivateWords::from_home(Some(&home), |_: &str| None, &listed);
    assert!(reading.problems.is_empty(), "{:?}", reading.problems);
    // The file that is not there is skipped, with a note.
    assert_eq!(
        reading.notes,
        [format!(
            "The file of private patterns `~/none.txt` that `{}` names is not there; it was \
             skipped.",
            words::CONFIG_KEY
        )]
    );
    let said = said_of(&words, "zorblat quuxtel frobnitz");
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[0].contains("(~/one.txt:1)"), "{said:?}");
    assert!(said[1].contains("(~/deep/two.txt:2)"), "{said:?}");
    assert!(
        said[2].ends_with("elsewhere.txt:1). Use a made-up name instead."),
        "{said:?}"
    );
}

/// The patterns of one made-up file, for the tests of patterns.
fn listed(patterns: &str) -> PrivateWords {
    let (words, problems) = PrivateWords::from_sources(|_: &str| None, &[(OWN, patterns)]);
    assert!(problems.is_empty(), "{problems:?}");
    words
}

#[test]
fn bad_example_patterns_of_several_words_and_addresses() {
    let patterns = format!(
        "{}\nmira@example\\.test\n@corp\\.example\\.test\n",
        word(r"mira[ _.\-]made-up")
    );
    let words = listed(&patterns);
    for found in [
        "by Mira Made-Up today",
        "mira.made-up",
        "mira_made-up",
        "MIRA-MADE-UP",
        "mail MIRA@example.test now",
        "<mira@example.test>",
        "anyone@corp.example.test",
    ] {
        assert!(has_word(&words, found), "{found}");
    }
    for missed in [
        "mira",
        "made-up",
        "mira made",
        "miramade-up",
        "mira made-upper",
        "mira@example.com",
    ] {
        assert!(!has_word(&words, missed), "{missed}");
    }
}

#[test]
fn a_private_word_is_allowed_inside_a_github_form_only() {
    let words = listed(&word("zanzibar"));
    for public in [
        "https://github.com/Zanzibar42/Repo",
        "git@github.com:zanzibar42/repo.git",
        "167581605+Zanzibar42@users.noreply.github.com",
        "zanzibar42@users.noreply.github.com",
    ] {
        assert!(!has_word(&words, public), "{public}");
    }
    for private in [
        "Zanzibar42",
        "zanzibar42@example.test",
        "https://github.com/other/zanzibar-notes",
        "https://github.com/zanzibar/zanzibar",
        "zanzibar and github.com/zanzibar42",
    ] {
        assert!(has_word(&words, private), "{private}");
    }
}

#[test]
fn a_pattern_with_lookbehind_or_lookahead_is_read_by_the_backtracking_engine() {
    // The last one has a back reference, which the fast engine cannot run even without the
    // lookaround: it is read in every text.
    let words = listed("(?<=id-)zorblat\nquuxtel(?=-x)\n(?<!no-)frobnitz\n(?<=x)(blor)\\1\n");
    for found in ["the ID-ZORBLAT", "quuxtel-x", "a frobnitz", "xBLORblor"] {
        assert!(has_word(&words, found), "{found}");
    }
    for missed in ["zorblat", "quuxtel-y", "no-frobnitz", "xblor", "blorblor"] {
        assert!(!has_word(&words, missed), "{missed}");
    }
    // In a GitHub form it is allowed too.
    assert!(!has_word(&words, "github.com/quuxtel-x"));
}

#[test]
fn a_finding_names_the_pattern_or_the_variable_and_never_what_matched() {
    let temp = TempDir::new("private-finding");
    temp.write("notes.txt", "fine\nby Zorblat and zanzibar\n");
    let own = format!("# made up\n\n{}\n", word("zorblat"));
    let (words, _) = PrivateWords::from_sources(variables, &[(OWN, &own)]);
    let findings = scan_files(temp.path(), &["notes.txt".to_owned()], &words, &[]);
    let said: Vec<String> = findings
        .iter()
        .map(|finding| {
            format!(
                "{} {}",
                finding.location.as_deref().unwrap_or_default(),
                finding.message
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            "notes.txt:2 has the value of `USERNAME` of this machine. Use a made-up name instead.",
            &format!("notes.txt:2 has a private pattern ({OWN}:3). Use a made-up name instead."),
        ]
    );
    assert!(
        said.iter()
            .all(|text| !text.to_lowercase().contains("zorblat"))
    );
    assert_nothing_private_is_said(&findings);
}

#[test]
fn an_account_that_a_pattern_matches_is_never_a_placeholder_in_a_path() {
    let path = format!("{}/admin/work", "/home");
    assert!(!has_profile_path(&path, &PrivateWords::default()));
    assert!(has_profile_path(&path, &listed(&word("admin"))));
}

#[test]
fn a_pattern_bound_to_the_start_and_end_of_a_line_is_found_in_a_longer_text() {
    let words = listed("^zorblat$\n");
    let lines = |text: &str| -> Vec<usize> {
        scan_text(text, &words, Origin::Content, PrivateWordRule::Applies)
            .into_iter()
            .map(|(line, _)| line)
            .collect()
    };
    assert_eq!(lines("fine\nZORBLAT\nok\n"), [2]);
    assert_eq!(lines("fine\r\nzorblat\r\nok"), [2]);
    assert!(lines("fine\na zorblat\n").is_empty());
}

#[test]
fn a_missing_file_is_skipped_and_a_note_says_so_without_failing() {
    let home = TempDir::new("private-patterns-notes");
    // No default file: no problem, and one note that names both files.
    let (_, reading) = read_below(home.path());
    assert!(reading.problems.is_empty());
    assert_eq!(reading.notes.len(), 1, "{:?}", reading.notes);
    assert!(reading.notes[0].contains(&format!("`{COMMON}`, `{OWN}`")));
    // A missing default file next to one that is read says nothing.
    home.write(&below(OWN), "zorblat\n");
    let (_, reading) = read_below(home.path());
    assert!(reading.problems.is_empty() && reading.notes.is_empty());
    // A file the setting names that is not there is worth a note, even next to one that is read.
    let reading = read_named(home.path(), &["~/none.txt", OWN]);
    assert!(reading.problems.is_empty());
    assert_eq!(reading.notes.len(), 1, "{:?}", reading.notes);
    assert!(reading.notes[0].contains("`~/none.txt`"));
    // An emptied setting reads nothing, and says so.
    let reading = read_named(home.path(), &[]);
    assert_eq!(reading.notes.len(), 1, "{:?}", reading.notes);
    assert!(reading.notes[0].contains(words::CONFIG_KEY));
}

#[test]
fn a_path_below_home_is_shown_with_a_tilde_whatever_its_case_and_slashes() {
    // A made-up home folder that is not there; the file below it is missing, so the note shows it.
    let home = format!("{}:{}Users{}Zanzibar", "C", "\\", "\\");
    let written = format!("{}:/users/ZANZIBAR/deep/none.txt", "c");
    let reading = read_named(Path::new(&home), &[&written]);
    let note = &reading.notes[0];
    if cfg!(windows) {
        assert!(note.contains("`~/deep/none.txt`"), "{note}");
        assert!(!note.to_lowercase().contains("zanzibar"), "{note}");
    }
    // In the same case it is found on every system.
    let written = format!("{home}{}deep{}none.txt", "\\", "\\");
    let reading = read_named(Path::new(&home), &[&written]);
    assert!(
        reading.notes[0].contains("`~/deep/none.txt`"),
        "{:?}",
        reading.notes
    );
    // A folder that only starts like the home folder is not below it.
    let written = format!("{home}-other{}none.txt", "\\");
    let reading = read_named(Path::new(&home), &[&written]);
    assert!(!reading.notes[0].contains('~'), "{:?}", reading.notes);
}

#[test]
fn a_pattern_that_starts_with_a_hash_is_written_with_a_backslash() {
    let words = listed("#zorblat\n\\#quuxtel\n");
    assert!(!has_word(&words, "#zorblat"));
    assert!(has_word(&words, "a #QUUXTEL b"));
    assert!(!has_word(&words, "quuxtel"));
}

#[test]
fn a_text_that_takes_the_backtracking_engine_too_long_counts_as_a_match() {
    // The back reference keeps the pattern out of the fast set, and the nested choice makes the
    // engine give up on a long run of the letter.
    let words = listed("(?=a)(a|aa)+\\1c\n");
    assert!(has_word(&words, &"a".repeat(40)));
    assert!(!has_word(&words, "b"));
    assert!(has_word(&words, "aac"));
}

#[test]
fn the_wider_form_of_a_pattern_with_a_choice_and_a_negative_lookahead_finds_what_it_should() {
    let words = listed("(?!bart)bar|baz\n");
    for found in ["bar", "a BAR b", "baz", "bartbaz", "xbaz"] {
        assert!(has_word(&words, found), "{found}");
    }
    for missed in ["bart", "barte", "ba", "zab"] {
        assert!(!has_word(&words, missed), "{missed}");
    }
}

/// The files of private patterns that the Git setting names in a repository whose local
/// settings end with `lines` (written as they are, so they may be no text).
fn listed_by_config(name: &str, lines: &[u8]) -> Listed {
    let temp = TempDir::new(name);
    assert!(temp.git(&["init", "--quiet"]));
    let config = temp.path().join(".git").join("config");
    let mut bytes = fs::read(&config).unwrap();
    bytes.extend(lines);
    fs::write(&config, bytes).unwrap();
    words::configured_files(&Repo::at(temp.path().to_path_buf()))
}

/// The notes that reading the listed files below a home folder that holds nothing gives.
fn notes_of(listed: &Listed) -> Vec<String> {
    let home = TempDir::new("private-patterns-empty-home");
    PrivateWords::from_home(Some(home.path()), |_: &str| None, listed)
        .1
        .notes
}

#[test]
fn a_value_of_the_setting_that_is_not_text_is_a_problem_that_does_not_quote_it() {
    let listed = listed_by_config(
        "private-patterns-not-text",
        b"[bugaboo]\n\tprivatePatterns =\n\tprivatePatterns = zorb\xFFlat.txt\n\tprivatePatterns = ~/one.txt\n",
    );
    assert_eq!(listed.files, ["~/one.txt"]);
    assert_eq!(listed.problems.len(), 1, "{:?}", listed.problems);
    assert!(
        !listed.problems[0].contains("zorb"),
        "{:?}",
        listed.problems
    );
    // When the only local value is no text, the list is not said to be emptied.
    let listed = listed_by_config(
        "private-patterns-only-not-text",
        b"[bugaboo]\n\tprivatePatterns = zorb\xFFlat.txt\n",
    );
    assert_eq!(listed.problems.len(), 1, "{:?}", listed.problems);
    assert!(!listed.emptied);
    let bare = Listed {
        files: Vec::new(),
        by_setting: true,
        ..Listed::defaults()
    };
    assert!(notes_of(&bare).is_empty());
}

#[test]
fn an_empty_value_last_or_alone_and_a_key_without_a_value_empty_the_list() {
    for (name, lines) in [
        (
            "private-patterns-emptied-last",
            &b"[bugaboo]\n\tprivatePatterns = ~/a\n\tprivatePatterns =\n"[..],
        ),
        (
            "private-patterns-emptied-alone",
            &b"[bugaboo]\n\tprivatePatterns =\n"[..],
        ),
        (
            "private-patterns-emptied-bare",
            &b"[bugaboo]\n\tprivatePatterns = ~/a\n\tprivatePatterns\n"[..],
        ),
    ] {
        let listed = listed_by_config(name, lines);
        assert!(listed.files.is_empty(), "{name}: {:?}", listed.files);
        assert!(
            listed.by_setting && listed.emptied && listed.problems.is_empty(),
            "{name}"
        );
        let notes = notes_of(&listed);
        assert_eq!(notes.len(), 1, "{name}: {notes:?}");
        assert!(notes[0].contains("empties the list"), "{name}: {notes:?}");
    }
}

#[test]
fn settings_that_git_cannot_read_give_the_default_files_and_a_note_without_values() {
    let listed = listed_by_config(
        "private-patterns-broken-config",
        b"[bugaboo\n\tprivatePatterns = zorblat.txt\n",
    );
    assert!(!listed.by_setting && listed.problems.is_empty());
    assert_eq!(listed.files, words::DEFAULT_FILES);
    assert_eq!(listed.notes.len(), 1, "{:?}", listed.notes);
    assert!(!listed.notes[0].contains("zorblat"), "{:?}", listed.notes);
    assert!(notes_of(&listed).contains(&listed.notes[0]));
}

#[test]
fn a_path_outside_home_shows_no_account_of_a_profile() {
    let home = TempDir::new("private-patterns-other-home");
    let drive = format!("{}:{}Users{}Zanzibar{}none.txt", "C", "/", "/", "/");
    let linux = format!("{}{}zanzibar{}none.txt", "/", "home/", "/");
    let notes: Vec<String> = [drive, linux]
        .iter()
        .flat_map(|path| read_named(home.path(), &[path]).notes)
        .collect();
    assert!(notes[0].contains("`C:/Users/***/none.txt`"), "{notes:?}");
    assert!(notes[2].contains("`/home/***/none.txt`"), "{notes:?}");
    assert!(
        notes
            .iter()
            .all(|note| !note.to_lowercase().contains("zanzibar"))
    );
}
