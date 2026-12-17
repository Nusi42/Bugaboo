//! The good and bad examples of TEST-RUNNER-PATTERNS.

use super::*;
use crate::source::Source;

/// A crate with a library, a program and a test program, each with one test.
fn sources() -> Vec<Source> {
    let test = |name: &str| format!("#[test]\nfn {name}() {{}}\n");
    vec![
        (
            "crates/bb-store/src/lib.rs".to_owned(),
            "mod migrations;\n#[cfg(test)]\n#[path = \"tests/sign_in/mod.rs\"]\nmod sign_in_tests;\n"
                .to_owned(),
        ),
        (
            "crates/bb-store/src/tests/sign_in/mod.rs".to_owned(),
            test("sec_01_every_route"),
        ),
        (
            "crates/bb-store/src/migrations/mod.rs".to_owned(),
            "#[cfg(test)]\nmod tests;\n".to_owned(),
        ),
        (
            "crates/bb-store/src/migrations/tests.rs".to_owned(),
            test("qry_04_groups"),
        ),
        (
            "crates/bb-store/tests/http/main.rs".to_owned(),
            "mod search_http;\n".to_owned(),
        ),
        (
            "crates/bb-store/tests/http/search_http.rs".to_owned(),
            test("perf_05_a_big_search"),
        ),
        (
            "crates/bb-store/tests/preview.rs".to_owned(),
            test("att_04_a_preview"),
        ),
    ]
}

fn known_of(sources: &[Source], packages: &[Package]) -> Known {
    let crates = Crates::of(sources);
    let mut known = Known {
        tests: crates.live_tests(),
        behind_cfg: crates.tests_behind_cfg(),
        ..Known::default()
    };
    known.add_packages(packages);
    known
}

/// A package as `cargo metadata` describes it, with its targets by name and kind.
fn package(name: &str, targets: &[(&str, &str)]) -> Package {
    Package {
        name: name.to_owned(),
        manifest_path: format!("crates/{name}/Cargo.toml").into(),
        dependencies: Vec::new(),
        targets: targets
            .iter()
            .map(|(target, kind)| metadata::Target {
                name: (*target).to_owned(),
                kind: vec![(*kind).to_owned()],
                src_path: format!("crates/{name}/{target}.rs").into(),
            })
            .collect(),
    }
}

/// The package of the sources, as Cargo names its targets.
fn packages() -> Vec<Package> {
    vec![package(
        "bb-store",
        &[
            ("bb_store", "lib"),
            ("bugaboo", "bin"),
            ("http", "test"),
            ("preview", "test"),
            ("build-script-build", "custom-build"),
        ],
    )]
}

fn known() -> Known {
    known_of(&sources(), &packages())
}

fn found(settings: &str) -> usize {
    problems(settings, &known()).map_or(usize::MAX, |found| found.len())
}

fn with_filter(filter: &str) -> String {
    format!("[[profile.default.overrides]]\nfilter = '{filter}'\nthreads-required = 2\n")
}

#[test]
fn the_names_are_those_the_runner_shows_inside_the_test_program() {
    assert_eq!(
        known().tests,
        [
            "att_04_a_preview",
            "migrations::tests::qry_04_groups",
            "search_http::perf_05_a_big_search",
            "sign_in_tests::sec_01_every_route",
        ]
    );
}

#[test]
fn good_example_every_part_names_a_test_a_crate_or_a_test_program() {
    let settings = format!(
        "{}[profile.default]\ndefault-filter = 'not binary(=bugaboo)'\n\
         [[profile.default.scripts]]\nfilter = 'package(bb-store) & binary(http) - binary(bb_store)'\n\
         [[profile.default.scripts]]\nfilter = '(package(bb-store) and not binary(bb_store))'\n",
        with_filter(
            "binary(preview) | test(/^search_http::perf_05_/) | test(/qry_04_|^migrations::tests::/)"
        )
    );
    assert_eq!(found(&settings), 0);
}

#[test]
fn bad_example_a_renamed_test_is_no_longer_named() {
    let settings = with_filter("test(/::search_http::perf_05_|::list_http::perf_05_/)");
    assert_eq!(
        found(&settings),
        2,
        "a leading `::` matches no test of a root either"
    );
    assert_eq!(
        found(&with_filter(
            "test(/search_http::perf_05_|list_http::perf_05_/)"
        )),
        1
    );
}

#[test]
fn bad_example_a_crate_or_folder_before_the_modules_matches_nothing() {
    assert_eq!(found(&with_filter("test(/bb-store::src::migrations/)")), 1);
    assert_eq!(found(&with_filter("test(/tests::http::search_http/)")), 1);
    assert_eq!(found(&with_filter("test(/^src::migrations::tests::/)")), 1);
    assert_eq!(
        found(&with_filter("test(/tests::sign_in::sec_01_/)")),
        1,
        "a module is named by its declaration, not by the folder `#[path]` names"
    );
}

#[test]
fn bad_example_a_group_an_empty_choice_or_a_pattern_without_slashes() {
    assert_eq!(found(&with_filter("test(/(search_http|x)::perf_05_/)")), 1);
    assert_eq!(found(&with_filter("test(/qry_04_|/)")), 1);
    assert_eq!(found(&with_filter("test(qry_04_)")), 1);
}

#[test]
fn bad_example_an_unknown_crate_program_or_predicate() {
    assert_eq!(found(&with_filter("package(bb-gone)")), 1);
    assert_eq!(found(&with_filter("binary(gone)")), 1);
    assert_eq!(found(&with_filter("binary(prev*)")), 1);
    assert_eq!(
        found(&with_filter("binary(bb-store)")),
        1,
        "the library is `bb_store`, and the program has a name of its own"
    );
    assert_eq!(found(&with_filter("kind(test)")), 1);
    assert_eq!(found(&with_filter("all()")), 1);
}

#[test]
fn bad_example_the_filters_of_other_profiles_scripts_and_default_filters_are_read_too() {
    assert_eq!(
        found("[[profile.ci.overrides]]\nfilter = 'test(/gone/)'\n"),
        1
    );
    assert_eq!(
        found("[[profile.ci.scripts]]\nfilter = 'test(/gone/)'\n"),
        1
    );
    assert_eq!(found("[profile.ci]\ndefault-filter = 'test(/gone/)'\n"), 1);
}

#[test]
fn good_example_settings_without_filters_have_nothing_to_find() {
    assert_eq!(found(""), 0);
    assert_eq!(found("[profile.default]\nslow-timeout = '60s'\n"), 0);
}

#[test]
fn bad_example_a_test_pattern_narrowed_by_another_part_cannot_be_checked() {
    for filter in [
        "package(bb-store) & test(/search_http::perf_05_/)",
        "binary(http) and test(/search_http::perf_05_/)",
        "binary(http) - test(/search_http::perf_05_/)",
        "not test(/search_http::perf_05_/)",
        "!test(/search_http::perf_05_/)",
    ] {
        assert_eq!(found(&with_filter(filter)), 1, "{filter}");
    }
}

#[test]
fn bad_example_a_test_behind_a_cfg_of_a_feature_cannot_be_named() {
    let mut sources = sources();
    sources[0].1.push_str(
        "#[cfg(any(windows, test))]\nmod log_file;\n#[cfg(feature = \"slow\")]\nmod slow;\n",
    );
    sources.push((
        "crates/bb-store/src/log_file.rs".to_owned(),
        "#[test]\nfn m1_f61_a_big_file() {}\n".to_owned(),
    ));
    sources.push((
        "crates/bb-store/src/slow.rs".to_owned(),
        "#[test]\nfn perf_09_a_slow_one() {}\n".to_owned(),
    ));
    let known = known_of(&sources, &packages());
    let judged = |filter: &str| {
        problems(&with_filter(filter), &known).unwrap_or_else(|error| panic!("{error}"))
    };
    assert!(
        judged("test(/^log_file::m1_f61_/)").is_empty(),
        "`any(windows, test)` holds"
    );
    let behind = judged("test(/^slow::perf_09_/)");
    assert_eq!(behind.len(), 1);
    assert!(
        behind[0].message.contains("cannot be named"),
        "{}",
        behind[0].message
    );
}

#[test]
fn good_and_bad_example_programs_are_named_as_cargo_names_its_targets() {
    let judged = |filter: &str| found(&with_filter(filter));
    assert_eq!(
        judged("binary(bb_store) | binary(bugaboo) | package(bb-store)"),
        0
    );
    assert_eq!(judged("binary(bb-store)"), 1, "the library is `bb_store`");
    assert_eq!(
        judged("binary(build-script-build)"),
        1,
        "a build script is no test program"
    );
}

#[test]
fn the_tests_of_xtask_count_too() {
    let xtask = vec![
        ("xtask/src/main.rs".to_owned(), "mod checks;\n".to_owned()),
        (
            "xtask/src/checks.rs".to_owned(),
            "#[test]\nfn good_example_one() {}\n".to_owned(),
        ),
    ];
    let known = known_of(&xtask, &[package("xtask", &[("xtask", "bin")])]);
    assert_eq!(known.tests, ["checks::good_example_one"]);
    assert!(known.binaries.contains("xtask"));
}
