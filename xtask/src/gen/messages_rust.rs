//! The Rust side of `cargo xtask gen messages`: constants and functions for the message keys in
//! `bb-core` (UX-07, M0-F01).
//!
//! A message without placeholders becomes a constant (`SERVER_NOT_FOUND`), a message with one
//! placeholder becomes a function whose parameter is the placeholder, typed by what the message
//! expects (`server_port_busy(port)`), and a message with several takes them as the named fields of
//! a struct of its own (`agent_work_summary(AgentWorkSummary { address, number })`), so a caller
//! cannot put two values in each other's place. TXT-CATALOG finds uses of keys by these names, so
//! the naming rule lives here once.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::Write as _;
use std::process::Stdio;
use std::sync::LazyLock;

use anyhow::{Context as _, bail};

use super::icu::{ArgKind, Placeholders, placeholders};
use crate::repo::Repo;

/// Where the generated Rust goes, relative to the repository root: a folder of parts and the module
/// that joins them, so no file grows past the size Git takes (GIT-FILES) or the ceiling of lines
/// (LINT-FILE-SIZE) as the catalog grows.
const FOLDER: &str = "crates/bb-core/src/message/generated";

/// How many parts the constants and functions are spread over: a key always lands in the same part
/// (by a hash of the key), so adding a message changes one part, and each part stays a few hundred
/// lines.
pub(crate) const PART_COUNT: usize = 64;

/// The module that joins the parts, relative to the repository root.
pub(crate) const OUTPUT: &str = "crates/bb-core/src/message/generated/mod.rs";

/// Whether `path` is a file of the generated Rust of the message keys: generated, so no check reads
/// it as code that names a key or a setting.
pub(crate) fn is_generated_part(path: &str) -> bool {
    path.strip_prefix(FOLDER)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// The name of the module of a part: `part_07`.
fn part_name(at: usize) -> String {
    format!("part_{at:02}")
}

/// The paths of every file of the generated Rust: the joining module first, then the parts.
pub(crate) static OUTPUTS: LazyLock<Vec<String>> = LazyLock::new(|| {
    std::iter::once(OUTPUT.to_owned())
        .chain((0..PART_COUNT).map(|at| format!("{FOLDER}/{}.rs", part_name(at))))
        .collect()
});

/// The part a key goes to: FNV-1a of its bytes, the same on every computer and in every run.
pub(crate) fn part_of(key: &str) -> usize {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let hash = key.bytes().fold(OFFSET, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(PRIME)
    });
    usize::try_from(hash % PART_COUNT as u64).unwrap_or(0)
}

/// Where the texts of every message go, sorted by key: a file of their own, so neither file grows
/// past the size Git takes (GIT-FILES).
pub(crate) const CATALOG_OUTPUT: &str = "crates/bb-core/src/message/catalog.generated.rs";

/// Where the keys of the mistakes of a search go, relative to the repository root. The search
/// language names the key of each mistake it makes as a `&str`, because a mistake carries its
/// words for the placeholders by name, not as the typed `Message` of `bb-core`.
pub(crate) const SEARCH_OUTPUT: &str = "crates/bb-searchlang/src/messages.rs";
/// The messages of the mistakes of a search start with this.
const SEARCH_PREFIX: &str = "search.mistake.";

/// The name a key has in Rust: `error.resource.not-found` becomes `error_resource_not_found`.
/// Constants use the upper-case spelling of the same name.
pub(crate) fn function_name(key: &str) -> String {
    key.chars()
        .map(|c| if c == '.' || c == '-' { '_' } else { c })
        .collect()
}

/// The constant name of a message without placeholders.
pub(crate) fn constant_name(key: &str) -> String {
    function_name(key).to_ascii_uppercase()
}

/// The messages of the catalog, sorted by key: made once and read by both files of the catalog.
pub(crate) struct Sorted<'a>(Vec<(&'a str, &'a str)>);

impl<'a> Sorted<'a> {
    /// The messages, sorted by key.
    pub(crate) fn new(messages: &'a [(String, String)]) -> Self {
        let mut sorted: Vec<(&str, &str)> = messages
            .iter()
            .map(|(key, text)| (key.as_str(), text.as_str()))
            .collect();
        sorted.sort_unstable_by(|a, b| a.0.cmp(b.0));
        Self(sorted)
    }
}

/// The texts of the generated Rust, by path (the joining module and every part), formatted like
/// `cargo fmt` would.
pub(crate) fn generate(
    repo: &Repo,
    sorted: &Sorted<'_>,
) -> anyhow::Result<Vec<(&'static str, String)>> {
    let mut names: BTreeMap<String, &str> = BTreeMap::new();
    let mut constants = vec![String::new(); PART_COUNT];
    let mut functions = vec![String::new(); PART_COUNT];
    for &(key, text) in &sorted.0 {
        if let Some(other) = names.insert(function_name(key), key) {
            bail!(
                "`{key}` and `{other}` would both be called `{}` in Rust; rename one",
                function_name(key)
            );
        }
        let found = placeholders(text).map_err(|problem| anyhow::anyhow!("{key}: {problem}"))?;
        let at = part_of(key);
        if found.is_empty() {
            let _ = write!(
                constants[at],
                "\n/// The message `{key}`.\npub const {}: MessageKey = MessageKey::new({key:?});\n",
                constant_name(key)
            );
        } else {
            functions[at].push_str(&function(key, &found));
        }
    }
    let mut files = Vec::with_capacity(PART_COUNT + 1);
    let mut joining = String::from(
        "//! Generated by `cargo xtask gen messages` from messages/en.json. Do not edit by hand.\n//!\n\
         //! The constants and functions of the message keys, spread over parts by a hash of the key.\n\n",
    );
    for at in 0..PART_COUNT {
        let _ = writeln!(joining, "mod {};", part_name(at));
    }
    joining.push('\n');
    for at in 0..PART_COUNT {
        let _ = writeln!(joining, "pub use {}::*;", part_name(at));
    }
    files.push((OUTPUT, format(repo, &joining)?));
    for (at, path) in OUTPUTS.iter().skip(1).enumerate() {
        let imports = if functions[at].is_empty() {
            "use super::super::MessageKey;"
        } else {
            "use super::super::{Message, MessageKey, Value};"
        };
        let source = format!(
            "//! Generated by `cargo xtask gen messages` from messages/en.json. Do not edit by hand.\n\n\
             {imports}\n{}{}",
            constants[at], functions[at]
        );
        files.push((path.as_str(), format(repo, &source)?));
    }
    Ok(files)
}

/// The text of `crates/bb-core/src/message/catalog.generated.rs`: every message with its text,
/// sorted by key.
pub(crate) fn generate_catalog(repo: &Repo, sorted: &Sorted<'_>) -> anyhow::Result<String> {
    let mut catalog = String::new();
    for (key, text) in &sorted.0 {
        let _ = writeln!(catalog, "    ({key:?}, {text:?}),");
    }
    let source = format!(
        "//! Generated by `cargo xtask gen messages` from messages/en.json. Do not edit by hand.\n\n\
         /// Every message, sorted by key.\npub(super) const CATALOG: &[(&str, &str)] = &[\n{catalog}];\n"
    );
    format(repo, &source)
}

/// The text of `crates/bb-searchlang/src/messages.rs`: one constant for the key of each mistake of a
/// search, named by the rest of the key (`search.mistake.unknown-field` is `UNKNOWN_FIELD`).
pub(crate) fn generate_search_keys(
    repo: &Repo,
    messages: &[(String, String)],
) -> anyhow::Result<String> {
    let mut keys: Vec<&str> = messages
        .iter()
        .filter_map(|(key, _)| key.strip_prefix(SEARCH_PREFIX).map(|_| key.as_str()))
        .collect();
    keys.sort_unstable();
    let mut constants = String::new();
    for key in keys {
        let _ = write!(
            constants,
            "\n/// The message `{key}`.\npub const {}: &str = {key:?};\n",
            constant_name(&key[SEARCH_PREFIX.len()..])
        );
    }
    let source = format!(
        "//! Generated by `cargo xtask gen messages` from messages/en.json. Do not edit by hand.\n\
         //!\n\
         //! The keys of the messages of the mistakes of a search (UX-07). A mistake carries one of\n\
         //! these keys and the words for its placeholders, never a sentence, so every language of\n\
         //! the app says it its own way.\n{constants}"
    );
    format(repo, &source)
}

fn function(key: &str, found: &Placeholders) -> String {
    if found.len() > 1 {
        return function_of_values(key, found);
    }
    let mut parameters = Vec::new();
    let mut values = Vec::new();
    for (name, kind) in found {
        let param = parameter_name(name);
        let (rust_type, value) = match kind {
            ArgKind::Text => (
                "impl std::fmt::Display",
                format!("Value::Text({param}.to_string())"),
            ),
            ArgKind::Select => ("&str", format!("Value::Text({param}.to_owned())")),
            ArgKind::Number => ("i64", format!("Value::Number({param})")),
            ArgKind::Date => ("jiff::Timestamp", format!("Value::Date({param})")),
        };
        parameters.push(format!("{param}: {rust_type}"));
        values.push(format!("({name:?}, {value})"));
    }
    format!(
        "\n/// The message `{key}`.\n#[must_use]\npub fn {}({}) -> Message {{\n    \
         Message::with_arguments(MessageKey::new({key:?}), vec![{}])\n}}\n",
        function_name(key),
        parameters.join(", "),
        values.join(", ")
    )
}

/// A message with several placeholders takes them as the named fields of a struct of its own
/// ([`values_name`]), never as arguments in a row: every caller names each value, so two values of
/// the same type cannot change places unseen (arguments in a row would be in the order of the
/// names, which tells the caller nothing).
fn function_of_values(key: &str, found: &Placeholders) -> String {
    let borrows = found
        .iter()
        .any(|(_, kind)| matches!(kind, ArgKind::Text | ArgKind::Select));
    let (lifetime, used) = if borrows { ("<'a>", "<'_>") } else { ("", "") };
    let mut fields = String::new();
    let mut values = Vec::new();
    for (name, kind) in found {
        let field = parameter_name(name);
        let (rust_type, value) = match kind {
            ArgKind::Text => (
                "&'a dyn std::fmt::Display",
                format!("Value::Text(values.{field}.to_string())"),
            ),
            ArgKind::Select => ("&'a str", format!("Value::Text(values.{field}.to_owned())")),
            ArgKind::Number => ("i64", format!("Value::Number(values.{field})")),
            ArgKind::Date => ("jiff::Timestamp", format!("Value::Date(values.{field})")),
        };
        let _ = write!(
            fields,
            "    /// The value of `{{{name}}}`.\n    pub {field}: {rust_type},\n"
        );
        values.push(format!("({name:?}, {value})"));
    }
    let values_type = values_name(key);
    format!(
        "\n/// The values of the message `{key}`, by name.\n#[derive(Clone, Copy)]\npub struct {values_type}{lifetime} {{\n{fields}}}\n\n\
         /// The message `{key}`.\n#[must_use]\npub fn {}(values: {values_type}{used}) -> Message {{\n    \
         Message::with_arguments(MessageKey::new({key:?}), vec![{}])\n}}\n",
        function_name(key),
        values.join(", ")
    )
}

/// The name of the struct of the values of a message with several placeholders: the name of its
/// function in upper camel case (`agent_work_summary` takes `AgentWorkSummary`).
pub(crate) fn values_name(key: &str) -> String {
    function_name(key)
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + chars.as_str()
            })
        })
        .collect()
}

/// A placeholder name as a Rust parameter: `due-date` becomes `due_date`, and a Rust keyword
/// gets a trailing underscore.
fn parameter_name(name: &str) -> String {
    bb_core::message::rust_name(name)
}

/// Runs `rustfmt` over generated code, so the file passes FMT-RUST without a second step.
pub(crate) fn format(repo: &Repo, source: &str) -> anyhow::Result<String> {
    let mut child = crate::tools::command("rustfmt")
        .args(["--edition", "2024"])
        .current_dir(repo.root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("could not run rustfmt; it is part of the pinned Rust toolchain")?;
    let mut stdin = child.stdin.take().context("rustfmt has no input")?;
    let input = source.to_owned();
    // Written from a thread so a large file cannot fill the pipe while rustfmt waits to write.
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child.wait_with_output().context("rustfmt did not finish")?;
    writer
        .join()
        .map_err(|_| anyhow::anyhow!("the rustfmt input thread stopped"))?
        .context("could not give the code to rustfmt")?;
    if !output.status.success() {
        bail!(
            "rustfmt rejected the generated code: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(crate::source::normalize(&String::from_utf8(output.stdout)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(messages: &[(&str, &str)]) -> Vec<(String, String)> {
        messages
            .iter()
            .map(|(k, t)| ((*k).to_owned(), (*t).to_owned()))
            .collect()
    }

    fn create(messages: &[(&str, &str)]) -> anyhow::Result<String> {
        // Every part joined, the module first: what a test looks for is in one of them.
        Ok(
            generate(&Repo::discover()?, &Sorted::new(&owned(messages)))?
                .into_iter()
                .map(|(_, text)| text)
                .collect(),
        )
    }

    #[test]
    fn keys_become_constants_and_functions() {
        let code = create(&[
            ("a.b-c", "Plain"),
            ("a.count", "{n, plural, one {# item} other {# items}}"),
            ("a.hi", "Hi {name}"),
        ])
        .unwrap();
        assert!(
            code.contains("pub const A_B_C: MessageKey = MessageKey::new(\"a.b-c\");"),
            "{code}"
        );
        assert!(code.contains("pub fn a_count(n: i64) -> Message"), "{code}");
        assert!(
            code.contains("pub fn a_hi(name: impl std::fmt::Display) -> Message"),
            "{code}"
        );
        assert!(!code.contains("CATALOG"), "{code}");
        let messages = owned(&[("a.hi", "Hi {name}"), ("a.b-c", "Plain")]);
        let catalog =
            generate_catalog(&Repo::discover().unwrap(), &Sorted::new(&messages)).unwrap();
        assert!(catalog.contains("(\"a.b-c\", \"Plain\"),"), "{catalog}");
        assert!(
            catalog.find("a.b-c") < catalog.find("a.hi"),
            "sorted by key"
        );
    }

    #[test]
    fn the_keys_of_the_mistakes_of_a_search_become_constants() {
        let owned: Vec<(String, String)> = [
            ("search.mistake.unknown-field", "x"),
            ("search.title", "y"),
            ("search.mistake.expected-filter", "z"),
        ]
        .iter()
        .map(|(k, t)| ((*k).to_owned(), (*t).to_owned()))
        .collect();
        let code = generate_search_keys(&Repo::discover().unwrap(), &owned).unwrap();
        assert!(
            code.contains("pub const UNKNOWN_FIELD: &str = \"search.mistake.unknown-field\";"),
            "{code}"
        );
        assert!(code.contains("pub const EXPECTED_FILTER"), "{code}");
        assert!(!code.contains("TITLE"), "{code}");
        assert!(code.find("EXPECTED_FILTER").unwrap() < code.find("UNKNOWN_FIELD").unwrap());
    }

    #[test]
    fn a_message_with_several_placeholders_takes_its_values_by_name() {
        let code = create(&[
            ("a.ready", "Attempt {number} is ready: {address}"),
            ("a.counts", "{a, number} of {b, number}"),
        ])
        .unwrap();
        assert!(code.contains("pub struct AReady<'a> {"), "{code}");
        assert!(
            code.contains("pub address: &'a dyn std::fmt::Display,"),
            "{code}"
        );
        assert!(
            code.contains("pub fn a_ready(values: AReady<'_>) -> Message"),
            "{code}"
        );
        // Numbers only: nothing is borrowed.
        assert!(code.contains("pub struct ACounts {"), "{code}");
        assert!(
            code.contains("pub fn a_counts(values: ACounts) -> Message"),
            "{code}"
        );
        assert_eq!(values_name("agent-work.summary"), "AgentWorkSummary");
    }

    #[test]
    fn names_that_collide_are_rejected() {
        assert!(create(&[("a-b.c", "x"), ("a.b-c", "y")]).is_err());
    }

    #[test]
    fn the_catalog_is_sorted_by_key() {
        let messages = owned(&[("b.x", "1"), ("a.y", "2")]);
        let code = generate_catalog(&Repo::discover().unwrap(), &Sorted::new(&messages)).unwrap();
        assert!(code.find("\"a.y\"").unwrap() < code.find("\"b.x\"").unwrap());
    }

    #[test]
    fn only_the_folder_of_the_parts_counts_as_generated_rust() {
        assert!(is_generated_part(
            "crates/bb-core/src/message/generated/part_07.rs"
        ));
        assert!(is_generated_part(
            "crates/bb-core/src/message/generated/mod.rs"
        ));
        assert!(!is_generated_part("crates/bb-app/src/generated/code.rs"));
        assert!(!is_generated_part(
            "crates/bb-core/src/message/generated_words.rs"
        ));
    }

    #[test]
    fn a_key_lands_in_the_same_part_every_time_and_the_parts_are_spread() {
        assert_eq!(part_of("search.label"), part_of("search.label"));
        let parts: std::collections::BTreeSet<usize> =
            (0..200).map(|at| part_of(&format!("a.key-{at}"))).collect();
        assert!(parts.len() > PART_COUNT / 2, "{parts:?}");
    }

    #[test]
    fn names_follow_the_one_rule() {
        assert_eq!(
            function_name("error.resource.not-found"),
            "error_resource_not_found"
        );
        assert_eq!(
            constant_name("error.resource.not-found"),
            "ERROR_RESOURCE_NOT_FOUND"
        );
    }
}
