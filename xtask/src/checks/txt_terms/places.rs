//! The kinds of place a bracket of the glossary may name, and what each one reads: the one table of
//! TXT-TERMS that maps the words of the glossary to the places of the repository (glossary rule 4).
//!
//! A *Don't say* entry may end with `for` and a kind of place in its bracket, as in
//! `state (in UI, for issues)`: the word is wrong only where that kind of thing is named, and right
//! everywhere else (the state of a release, of agent work). The glossary names no path of the code;
//! the table below says where each kind stands. Examples, for `issues`:
//!
//! - read: the message `issues.…` and `sub-issues.…`, the page `userDocs/issues/…`, the API schema
//!   `IssueItem` and its properties, and a path with `/issues` in it;
//! - not read: the message `releases.…`, the page `userDocs/agents/…`, the property `ReleaseItem.state`
//!   and the parameter `state` of OAuth.

/// One kind of place, by the word the glossary names it with.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct PlaceKind {
    /// The word after `for` in a bracket of the glossary.
    pub(super) word: &'static str,
    /// The starts of the keys of the messages that name it.
    messages: &'static [&'static str],
    /// The folders of the user documentation about it.
    docs: &'static [&'static str],
    /// The start of the names of the API schemas about it (their properties and values too).
    schemas: &'static [&'static str],
    /// A part of the API paths about it.
    paths: &'static [&'static str],
}

/// Every kind of place a bracket may name.
pub(super) const PLACE_KINDS: &[PlaceKind] = &[PlaceKind {
    word: "issues",
    messages: &["issues.", "issue.", "sub-issues.", "related-issues."],
    docs: &["userDocs/issues/", "userDocs/workflows/"],
    schemas: &["Issue"],
    paths: &["/issues"],
}];

/// The kind of place a bracket names after `for`, if it names one: the word, and the kind when the
/// table knows it.
pub(super) fn named_in(bracket: &str) -> Option<(String, Option<&'static PlaceKind>)> {
    bracket.split(',').map(str::trim).find_map(|part| {
        let word = part.strip_prefix("for ")?.trim();
        Some((
            word.to_owned(),
            PLACE_KINDS.iter().find(|kind| kind.word == word),
        ))
    })
}

impl PlaceKind {
    /// Whether the place of a text (its key: `messages/en.json#key`, `userDocs/…`, `api:kind name`)
    /// is one of this kind.
    pub(super) fn holds(&self, key: &str) -> bool {
        if let Some((file, message)) = key.split_once('#') {
            return file.starts_with("messages/")
                && self.messages.iter().any(|start| message.starts_with(start));
        }
        if let Some(name) = key.strip_prefix("api:") {
            let (kind, place) = name.split_once(' ').unwrap_or((name, ""));
            return match kind {
                "path" => self.paths.iter().any(|part| place.contains(part)),
                "schema" | "property" | "enum" => {
                    self.schemas.iter().any(|start| place.starts_with(start))
                }
                _ => false,
            };
        }
        self.docs.iter().any(|folder| key.starts_with(folder))
    }
}
