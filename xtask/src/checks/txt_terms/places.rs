//! The kinds of place where a word of the glossary's *Don't say* column is right, and what each one
//! reads: the one table of TXT-TERMS that maps the words of the glossary to the places of the
//! repository (glossary rule 4).
//!
//! A *Don't say* entry may say in its bracket, after `right for`, the kinds of thing its word is
//! right for, as in `state (in UI, right for releases, agents and apps)`: the word is still checked
//! everywhere, and only the places of those kinds are left out. The glossary names no path of the
//! code; the table below says where each kind stands. Examples:
//!
//! - `releases`: the message `releases.state-line`, the API schema `ReleaseItem` and its property
//!   `state`, `ChangeReleaseBody.state`; not the message `board.x` or the property `IssueItem.state`;
//! - `agents`: the message `issue-field.agent-state`, the schema `AgentWorkState`, the property
//!   `ProposalBody.state`, the page `userDocs/agents/README.md`; not `issue-field.status`;
//! - `apps`: the parameter `state` of `getAuthorization` (OAuth, RFC 6749) and
//!   `AuthorizationParams.state`; not a parameter `state` of a route of issues.

/// The words that start the part of a bracket naming where its word is right.
const RIGHT_FOR: &str = "right for ";

/// One kind of place, by the word the glossary names it with.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct PlaceKind {
    /// The word in the bracket of the glossary.
    pub(super) word: &'static str,
    /// The starts of the keys of the messages about it.
    messages: &'static [&'static str],
    /// The starts of the pages of the user documentation about it.
    docs: &'static [&'static str],
    /// The starts of the names of the API schemas about it (their properties and values too).
    schemas: &'static [&'static str],
    /// The operation IDs whose parameters are about it.
    operations: &'static [&'static str],
}

/// Every kind of place a bracket may name.
pub(super) const PLACE_KINDS: &[PlaceKind] = &[
    PlaceKind {
        word: "releases",
        messages: &["releases."],
        docs: &["userDocs/planning/releases"],
        schemas: &["Release", "ChangeRelease"],
        operations: &[],
    },
    PlaceKind {
        word: "agents",
        messages: &["agents.", "agent-work.", "issue-field.agent-"],
        docs: &["userDocs/agents/"],
        schemas: &[
            "Agent",
            "HandOver",
            "Proposal",
            "StandingRule",
            "WorkBody",
            "GivingState",
        ],
        operations: &[],
    },
    PlaceKind {
        word: "apps",
        messages: &[],
        docs: &[],
        schemas: &["Authorization"],
        operations: &["getAuthorization"],
    },
];

/// The kinds of place a bracket names after `right for` (`releases, agents and apps`), each with
/// the kind when the table knows it.
pub(super) fn right_for(bracket: &str) -> Vec<(String, Option<&'static PlaceKind>)> {
    let Some(at) = bracket.find(RIGHT_FOR) else {
        return Vec::new();
    };
    bracket[at + RIGHT_FOR.len()..]
        .split(',')
        .flat_map(|part| part.split(" and "))
        .map(str::trim)
        .filter(|word| !word.is_empty())
        .map(|word| {
            (
                word.to_owned(),
                PLACE_KINDS.iter().find(|kind| kind.word == word),
            )
        })
        .collect()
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
                "schema" | "property" | "enum" => {
                    self.schemas.iter().any(|start| place.starts_with(start))
                }
                "parameter" => place
                    .split_once('.')
                    .is_some_and(|(operation, _)| self.operations.contains(&operation)),
                _ => false,
            };
        }
        self.docs.iter().any(|start| key.starts_with(start))
    }
}
