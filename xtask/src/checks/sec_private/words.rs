//! The private patterns: the files they come from, the words of the machine, where they match in a
//! text, and the GitHub forms in which a login is public.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use regex::{Regex, RegexBuilder, RegexSet, RegexSetBuilder};

use super::{Repo, Span};
use crate::source::decode_text;

/// The files of private patterns in the order they are read: the one that all repositories of a
/// person share, then the one of this repository.
pub(super) const DEFAULT_FILES: [&str; 2] = [
    "~/.config/common/private-patterns.txt",
    "~/.config/bugaboo/private-patterns.txt",
];
/// The Git setting that names other files, one path per value (`git config --add`).
pub(super) const CONFIG_KEY: &str = "bugaboo.privatePatterns";
/// The starts of a path below the home folder.
const HOME_PREFIXES: [&str; 2] = ["~/", "~\\"];
/// The domain of the noreply addresses of GitHub.
const NOREPLY_DOMAIN: &str = "@users.noreply.github.com";
/// The starts of a link to an account or a repository of GitHub (the web and the SSH form).
const GITHUB_LINKS: [&str; 2] = ["github.com/", "github.com:"];

/// Where a pattern came from. A finding names this, never what matched.
pub(super) enum Source {
    /// The value of a variable that names the account or the computer.
    Variable(&'static str),
    /// A line of a file of private patterns, the file written with `~` for the home folder.
    File { shown: String, line: usize },
}

impl Source {
    /// What a line holds when this pattern matches in it, for a finding.
    pub(super) fn described(&self) -> String {
        match self {
            Self::Variable(name) => format!("the value of `{name}` of this machine"),
            Self::File { shown, line } => format!("a private pattern ({shown}:{line})"),
        }
    }
}

/// The pattern of a name of the machine: a word in any case that ends where a letter ends.
pub(super) fn word_pattern(value: &str) -> String {
    format!(r"(?:^|[^\p{{L}}]){}(?:[^\p{{L}}]|$)", regex::escape(value))
}

/// The patterns of the lines of a file: one regular expression per line; blank lines and lines
/// that start with `#` are left out, and so is the space at either end of a line.
pub(super) fn pattern_lines(shown: &str, text: &str) -> Vec<(Source, String)> {
    text.lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(line, pattern)| {
            (
                Source::File {
                    shown: shown.to_owned(),
                    line,
                },
                pattern.to_owned(),
            )
        })
        .collect()
}

/// The files that the Git setting names, or the default files when it is not set. An empty value
/// empties the list of the values before it, so a repository can turn off the files of a wider
/// setting.
pub(super) fn configured_files(repo: &Repo) -> Vec<String> {
    // Git answers with an error when the setting is not there.
    let Ok(bytes) = repo.git_bytes(&["config", "--get-all", CONFIG_KEY]) else {
        return DEFAULT_FILES.map(str::to_owned).into();
    };
    let mut files = Vec::new();
    for value in String::from_utf8_lossy(&bytes).lines().map(str::trim) {
        if value.is_empty() {
            files.clear();
        } else {
            files.push(value.to_owned());
        }
    }
    files
}

/// Where a path of the list is on the disk (`~/` is the home folder), if it can be found.
fn located(path: &str, home: Option<&Path>) -> Option<PathBuf> {
    match HOME_PREFIXES
        .iter()
        .find_map(|prefix| path.strip_prefix(prefix))
    {
        Some(rest) => home.map(|home| home.join(rest)),
        None => Some(PathBuf::from(path)),
    }
}

/// A path as a finding shows it: below the home folder with `~`, never with the profile.
fn shown(path: &str, home: Option<&Path>) -> String {
    let below_home = home.and_then(|home| Path::new(path).strip_prefix(home).ok());
    match below_home {
        Some(rest) => {
            let parts: Vec<String> = rest
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect();
            format!("~/{}", parts.join("/"))
        }
        None => path.replace('\\', "/"),
    }
}

/// The patterns of the files, in their order, and what is wrong with a file that is there and
/// cannot be read as text. A file that is not there is left out without a word.
pub(super) fn read_files(
    paths: &[String],
    home: Option<&Path>,
) -> (Vec<(Source, String)>, Vec<String>) {
    let mut patterns = Vec::new();
    let mut problems = Vec::new();
    for path in paths {
        let Some(file) = located(path, home) else {
            continue;
        };
        let shown = shown(path, home);
        let text = match fs::read(&file) {
            Ok(bytes) => decode_text(&bytes),
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(_) => None,
        };
        match text {
            Some(text) => patterns.extend(pattern_lines(&shown, &text)),
            None => problems.push(format!(
                "The file of private patterns `{shown}` cannot be read as text, so it was not \
                 used. Fix or remove the file."
            )),
        }
    }
    (patterns, problems)
}

/// A pattern that the fast engine refused (lookaround, back references), kept for the
/// backtracking engine.
struct Backtracking {
    source: usize,
    regex: fancy_regex::Regex,
    /// Whether the pattern without its lookaround is in the set: a text that this wider pattern
    /// does not match cannot match the pattern either, so only the texts it matches are read
    /// again with the slow engine.
    in_set: bool,
}

/// A member of the set of patterns: a pattern of the fast engine, or the wider form of a pattern
/// of the backtracking engine; by its place in its list.
#[derive(Clone, Copy)]
enum Member {
    Fast(usize),
    Backtracking(usize),
}

/// The pattern without its lookaround, for the fast engine: wider than the pattern, since a
/// lookaround only takes matches away. `None` when the pattern has other parts that the fast
/// engine cannot run (back references, atomic groups and the like).
fn without_lookaround(pattern: &str) -> Option<String> {
    use fancy_regex::Expr;
    fn widened(expr: &Expr) -> Option<Expr> {
        Some(match expr {
            Expr::LookAround(..) => Expr::Empty,
            Expr::Concat(children) => {
                Expr::Concat(children.iter().map(widened).collect::<Option<_>>()?)
            }
            Expr::Alt(children) => Expr::Alt(children.iter().map(widened).collect::<Option<_>>()?),
            Expr::Group(child) => Expr::Group(std::sync::Arc::new(widened(child)?)),
            Expr::Repeat {
                child,
                lo,
                hi,
                greedy,
            } => Expr::Repeat {
                child: Box::new(widened(child)?),
                lo: *lo,
                hi: *hi,
                greedy: *greedy,
            },
            Expr::Empty
            | Expr::Any { .. }
            | Expr::Assertion(_)
            | Expr::Literal { .. }
            | Expr::Delegate { .. } => expr.clone(),
            _ => return None,
        })
    }
    let tree = Expr::parse_tree(pattern).ok()?;
    let mut text = String::new();
    widened(&tree.expr)?.to_str(&mut text, 0);
    Some(text)
}

/// The patterns, ready to be found in a text in any case. Each is compiled with the `regex`
/// engine, which runs in time linear in the text, and all of those are looked for in one pass;
/// only a pattern that engine refuses is compiled with `fancy-regex`, and read only in a text that
/// the pattern without its lookaround matches.
#[derive(Default)]
pub(super) struct Patterns {
    /// Where each pattern came from, by its number.
    sources: Vec<Source>,
    /// The patterns of the fast engine with the number of their source.
    fast: Vec<(usize, Regex)>,
    backtracking: Vec<Backtracking>,
    /// What the set holds, in its order.
    members: Vec<Member>,
    /// The members, looked for in one pass; `None` when they are too large together.
    set: Option<RegexSet>,
}

impl Patterns {
    /// The patterns, and a problem for each that neither engine accepts (named by its file and
    /// line, never by its text).
    pub(super) fn build(entries: Vec<(Source, String)>) -> (Self, Vec<String>) {
        let mut built = Self::default();
        let mut problems = Vec::new();
        let mut member_texts = Vec::new();
        let compiles = |text: &str| RegexBuilder::new(text).case_insensitive(true).build();
        for (source, text) in entries {
            let number = built.sources.len();
            if let Ok(regex) = compiles(&text) {
                built.members.push(Member::Fast(built.fast.len()));
                built.fast.push((number, regex));
                member_texts.push(text);
            } else if let Ok(regex) = fancy_regex::RegexBuilder::new(&text)
                .case_insensitive(true)
                .build()
            {
                let wider = without_lookaround(&text).filter(|wider| compiles(wider).is_ok());
                if let Some(wider) = &wider {
                    built
                        .members
                        .push(Member::Backtracking(built.backtracking.len()));
                    member_texts.push(wider.clone());
                }
                built.backtracking.push(Backtracking {
                    source: number,
                    regex,
                    in_set: wider.is_some(),
                });
            } else {
                // The error of an engine quotes the pattern, so it is not passed on.
                problems.push(match &source {
                    Source::File { shown, line } => format!(
                        "`{shown}:{line}` is not a regular expression, so it was not used. Fix \
                         the line."
                    ),
                    Source::Variable(name) => {
                        format!("The value of `{name}` could not be used as a private word.")
                    }
                });
            }
            built.sources.push(source);
        }
        if !member_texts.is_empty() {
            built.set = RegexSetBuilder::new(&member_texts)
                .case_insensitive(true)
                .build()
                .ok();
        }
        (built, problems)
    }

    pub(super) fn source(&self, number: usize) -> &Source {
        &self.sources[number]
    }

    /// Whether any pattern matches somewhere in the text, in a public form or not.
    pub(super) fn matches_anywhere(&self, text: &str) -> bool {
        let (fast, backtracking) = self.candidates(text);
        !fast.is_empty()
            || backtracking
                .into_iter()
                .any(|at| self.backtracking[at].regex.is_match(text).unwrap_or(true))
    }

    /// The patterns that may match in the text, by their place in `fast` and in `backtracking`:
    /// those of the fast engine match, those of the backtracking engine have to be read.
    fn candidates(&self, text: &str) -> (Vec<usize>, Vec<usize>) {
        let mut fast = Vec::new();
        let mut backtracking = Vec::new();
        if let Some(set) = &self.set {
            for found in set.matches(text) {
                match self.members[found] {
                    Member::Fast(at) => fast.push(at),
                    Member::Backtracking(at) => backtracking.push(at),
                }
            }
            backtracking
                .extend((0..self.backtracking.len()).filter(|at| !self.backtracking[*at].in_set));
        } else {
            fast.extend((0..self.fast.len()).filter(|at| self.fast[*at].1.is_match(text)));
            backtracking.extend(0..self.backtracking.len());
        }
        (fast, backtracking)
    }

    /// Where the patterns match in the text, outside the GitHub forms: the number of the source
    /// and the bytes from and to of each match, from its first to its last letter or digit (the
    /// characters around a word that a pattern needs are not part of the name).
    pub(super) fn spans(&self, text: &str) -> Vec<(usize, Span)> {
        let (fast, backtracking) = self.candidates(text);
        let mut found = Vec::new();
        for at in fast {
            let (source, regex) = &self.fast[at];
            found.extend(
                all_spans(text, |pos| {
                    regex.find_at(text, pos).map(|m| (m.start(), m.end()))
                })
                .into_iter()
                .map(|span| (*source, span)),
            );
        }
        for at in backtracking {
            let pattern = &self.backtracking[at];
            // A text that takes the engine too long counts as a match: the guard does not let
            // through what it could not read.
            let mut failed = false;
            let spans = all_spans(text, |pos| {
                if failed {
                    return None;
                }
                if let Ok(found) = pattern.regex.find_from_pos(text, pos) {
                    found.map(|m| (m.start(), m.end()))
                } else {
                    failed = true;
                    Some((pos, text.len()))
                }
            });
            found.extend(spans.into_iter().map(|span| (pattern.source, span)));
        }
        if found.is_empty() {
            return found;
        }
        let public = github_forms(text);
        found.retain(|(_, (from, to))| !public.iter().any(|(a, b)| a <= from && to <= b));
        found
    }
}

/// Every match of a pattern, also those that overlap (a word right after another shares the
/// character between them), each cut to its letters and digits; an empty match is none.
fn all_spans(text: &str, mut find: impl FnMut(usize) -> Option<Span>) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut pos = 0;
    while pos < text.len() {
        let Some((from, to)) = find(pos) else {
            break;
        };
        if to > from {
            spans.push(trimmed(text, from, to));
        }
        pos = from + text[from..].chars().next().map_or(1, char::len_utf8);
    }
    spans
}

/// The part of a match from its first to its last letter or digit (the whole match if it has
/// none).
fn trimmed(text: &str, from: usize, to: usize) -> Span {
    let part = &text[from..to];
    let first = part.find(char::is_alphanumeric);
    let last = part
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_alphanumeric())
        .map(|(at, c)| at + c.len_utf8());
    match (first, last) {
        (Some(first), Some(last)) => (from + first, from + last),
        _ => (from, to),
    }
}

/// Where a login stands in a GitHub form, in the text: the login of `github.com/<login>` and a
/// noreply address as a whole. A private word inside one of these is public by nature.
pub(super) fn github_forms(text: &str) -> Vec<Span> {
    let lower = text.to_ascii_lowercase();
    let login = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let mut spans = Vec::new();
    for link in GITHUB_LINKS {
        for (at, _) in lower.match_indices(link) {
            let start = at + link.len();
            let length = lower[start..]
                .find(|c: char| !login(c))
                .unwrap_or(lower.len() - start);
            if length > 0 {
                spans.push((start, start + length));
            }
        }
    }
    for (at, _) in lower.match_indices(NOREPLY_DOMAIN) {
        let start = lower[..at]
            .rfind(|c: char| !(login(c) || c == '+'))
            .map_or(0, |found| found + 1);
        if start < at {
            spans.push((start, at + NOREPLY_DOMAIN.len()));
        }
    }
    spans
}
