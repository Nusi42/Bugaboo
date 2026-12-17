//! TEST-RUNNER-PATTERNS: every filter in the settings of the Rust test runner names tests, crates
//! and test programs that exist (architecture §11).
//!
//! The settings (`.config/nextest.toml`) pick tests by parts of their names: the tests that run
//! alone, that start first, that run one at a time. The runner takes a pattern that matches nothing
//! without a word, so a renamed test would drop out of its list unseen and run beside the others
//! again. This check reads every filter of the settings: of each override, each script and each
//! `default-filter`, in every profile.
//!
//! - `test(/…/)` is split at its `|`, and each choice must match the name of a test that can run
//!   as the runner shows it, inside its test program and not anchored
//!   (`required_tests::Crates::live_tests`, the one definition of a test that can run), in any
//!   member of the workspace (`arch_map_sync::rust_members`; `xtask` too). A choice that is
//!   empty, or a group of its own choices (`(a|b)`), is refused: written out, each choice is
//!   checked. A test that only a `cfg` of a feature, a system or `not(…)` switches off cannot be
//!   named, and the finding says so.
//! - A `test(…)` in a filter that also narrows with `&`, `and`, `-`, `not` or `!` is refused: each part
//!   would be judged alone, so `package(a) & test(/b/)` could pass and select nothing. Such a list
//!   is written as one `test(/…/)` for each test or module.
//! - `package(…)` must name a crate of the workspace, and `binary(…)` a test program of it, by the
//!   name itself, as `cargo metadata` names its targets.
//! - Anything else (another predicate, a `test(…)` that is no pattern between slashes, a glob) is
//!   refused, because this check cannot tell whether it selects anything.

use std::collections::BTreeSet;

use super::arch_map_sync::rust_members;
use super::required_tests::{Crates, rust_sources};
use super::{Check, Context, Finding};
use crate::metadata::{self, Package};
use crate::source::read_text;

/// The settings of the test runner.
const SETTINGS: &str = ".config/nextest.toml";

/// The kind of target Cargo gives a build script, which is no test program.
const BUILD_SCRIPT: &str = "custom-build";

/// The words of a filter that join predicates.
const OPERATORS: [&str; 3] = ["not", "and", "or"];

/// The words and signs of a filter that narrow what another part selects.
const NARROWING_WORDS: [&str; 2] = ["and", "not"];
const NARROWING_SIGNS: [char; 3] = ['&', '-', '!'];

pub(crate) struct TestRunnerPatterns;

impl Check for TestRunnerPatterns {
    fn id(&self) -> &'static str {
        "TEST-RUNNER-PATTERNS"
    }

    fn run(&self, context: &Context<'_>) -> anyhow::Result<Vec<Finding>> {
        let repo = context.repo;
        let settings = read_text(repo, SETTINGS)?;
        let members = rust_members(repo.root())?;
        let in_a_member = |file: &str| {
            members
                .iter()
                .any(|member| file.starts_with(&format!("{member}/")))
        };
        let sources = rust_sources(repo, in_a_member)?;
        let crates = Crates::of(&sources);
        let mut known = Known {
            tests: crates.live_tests(),
            behind_cfg: crates.tests_behind_cfg(),
            ..Known::default()
        };
        known.add_packages(&metadata::load(repo.root())?);
        problems(&settings, &known)
    }
}

/// What the filters may name: the tests that can run (and those only a `cfg` switches off, for the
/// words of a finding), the crates and the test programs.
#[derive(Default)]
struct Known {
    tests: Vec<String>,
    behind_cfg: Vec<String>,
    packages: BTreeSet<String>,
    binaries: BTreeSet<String>,
}

impl Known {
    /// The packages of the workspace and their test programs, by the names Cargo gives them: every
    /// target but a build script is a program the runner can name.
    fn add_packages(&mut self, packages: &[Package]) {
        for package in packages {
            self.packages.insert(package.name.clone());
            let programs = package
                .targets
                .iter()
                .filter(|target| target.kind.iter().any(|kind| kind != BUILD_SCRIPT));
            self.binaries
                .extend(programs.map(|target| target.name.clone()));
        }
    }
}

/// What is wrong with the filters of `settings`.
fn problems(settings: &str, known: &Known) -> anyhow::Result<Vec<Finding>> {
    let mut findings = Vec::new();
    for filter in filters(settings)? {
        findings.extend(judge_filter(&filter, known));
    }
    Ok(findings)
}

/// Every filter of the settings: of each override, each script and each `default-filter`, in
/// every profile.
fn filters(settings: &str) -> anyhow::Result<Vec<String>> {
    let value: toml::Table = toml::from_str(settings)?;
    let profiles = value.get("profile").and_then(toml::Value::as_table);
    let mut found = Vec::new();
    for profile in profiles.into_iter().flat_map(toml::Table::values) {
        found.extend(
            profile
                .get("default-filter")
                .and_then(toml::Value::as_str)
                .map(str::to_owned),
        );
        for list in ["overrides", "scripts"] {
            let entries = profile.get(list).and_then(toml::Value::as_array);
            found.extend(
                entries
                    .into_iter()
                    .flatten()
                    .filter_map(|each| each.get("filter").and_then(toml::Value::as_str))
                    .map(str::to_owned),
            );
        }
    }
    Ok(found)
}

/// The findings of one filter, read predicate by predicate.
fn judge_filter(filter: &str, known: &Known) -> Vec<Finding> {
    let mut findings = Vec::new();
    let (mut narrows, mut tests) = (false, false);
    let mut rest = filter;
    loop {
        let trimmed = rest.trim_start_matches(|c: char| c.is_whitespace() || "|&-!()".contains(c));
        narrows |= rest[..rest.len() - trimmed.len()].contains(NARROWING_SIGNS);
        rest = trimmed;
        if rest.is_empty() {
            break;
        }
        let length = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let (word, after) = rest.split_at(length);
        if OPERATORS.contains(&word) && !after.starts_with('(') {
            narrows |= NARROWING_WORDS.contains(&word);
            rest = after;
            continue;
        }
        let Some((argument, tail)) = after.strip_prefix('(').and_then(argument_of) else {
            findings.push(unreadable(rest));
            return findings;
        };
        tests |= word == "test";
        findings.extend(judge_predicate(word, argument, known));
        rest = tail;
    }
    if narrows && tests {
        findings.push(Finding::at(
            SETTINGS,
            format!(
                "`{}` narrows a `test(…)` with `&`, `and`, `-`, `not` or `!`, so its parts cannot be \
                 checked one by one and it may select nothing: write one `test(/…/)` for each \
                 test or module instead",
                filter.trim()
            ),
        ));
    }
    findings
}

/// The argument of a predicate whose `(` is already taken off, and what follows it: a pattern
/// between slashes ends at `/)`, anything else at `)`.
fn argument_of(inside: &str) -> Option<(&str, &str)> {
    if let Some(pattern) = inside.strip_prefix('/') {
        let end = pattern.find("/)")?;
        Some((&inside[..end + 2], &pattern[end + 2..]))
    } else {
        let end = inside.find(')')?;
        Some((&inside[..end], &inside[end + 1..]))
    }
}

/// The findings of one predicate `word(argument)`.
fn judge_predicate(word: &str, argument: &str, known: &Known) -> Vec<Finding> {
    match word {
        "test" => match argument
            .strip_prefix('/')
            .and_then(|inner| inner.strip_suffix('/'))
        {
            Some(pattern) => judge_pattern(pattern, known),
            None => vec![unreadable(&format!("test({argument})"))],
        },
        "package" => judge_name(word, argument, &known.packages, "a crate of the workspace"),
        "binary" => judge_name(word, argument, &known.binaries, "a test program"),
        _ => vec![unreadable(&format!("{word}({argument})"))],
    }
}

/// The finding for a name of `package(…)` or `binary(…)`, if it has one.
fn judge_name(word: &str, argument: &str, names: &BTreeSet<String>, what: &str) -> Vec<Finding> {
    let name = argument.strip_prefix('=').unwrap_or(argument).trim();
    if name.contains(['/', '*', '?', '[', '~']) {
        return vec![unreadable(&format!("{word}({argument})"))];
    }
    if names.contains(name) {
        Vec::new()
    } else {
        vec![Finding::at(
            SETTINGS,
            format!("`{word}({argument})` names no {what}: it was renamed or deleted"),
        )]
    }
}

/// The findings of the pattern of a `test(/…/)`, choice by choice.
fn judge_pattern(pattern: &str, known: &Known) -> Vec<Finding> {
    if pattern.contains(['(', ')']) {
        return vec![Finding::at(
            SETTINGS,
            format!(
                "`{pattern}` holds a group: write each of its choices out as a choice of its own, \
                 so each is checked"
            ),
        )];
    }
    pattern
        .split('|')
        .filter_map(|choice| judge_choice(choice, known))
        .collect()
}

/// The finding for one choice of a pattern (no group in it), if it has one.
fn judge_choice(choice: &str, known: &Known) -> Option<Finding> {
    if choice.is_empty() {
        return Some(Finding::at(
            SETTINGS,
            "a pattern has an empty choice, which selects every test: take out the extra `|`",
        ));
    }
    let matcher = match regex::Regex::new(choice) {
        Ok(matcher) => matcher,
        Err(error) => return Some(Finding::at(SETTINGS, format!("`{choice}`: {error}"))),
    };
    let any_of = |names: &[String]| names.iter().any(|name| matcher.is_match(name));
    if any_of(&known.tests) {
        None
    } else if any_of(&known.behind_cfg) {
        Some(Finding::at(
            SETTINGS,
            format!(
                "`{choice}` matches only tests that a `cfg` of a feature, a system or `not(…)` \
                 switches off, and a test behind such a `cfg` cannot be named here: whether it \
                 runs depends on the build"
            ),
        ))
    } else {
        Some(Finding::at(
            SETTINGS,
            format!(
                "`{choice}` matches no test that can run, by the name the runner shows (the \
                 modules inside the test program, no crate or folder): the test was renamed or \
                 deleted; change the pattern to its name, or take it out"
            ),
        ))
    }
}

/// The finding for a part of a filter this check cannot read.
fn unreadable(part: &str) -> Finding {
    Finding::at(
        SETTINGS,
        format!(
            "`{part}` cannot be checked: write tests as `test(/…/)`, crates as `package(name)` and \
             test programs as `binary(name)`, so the check can see that each names something"
        ),
    )
}

#[cfg(test)]
mod tests;
