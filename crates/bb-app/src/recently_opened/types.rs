//! What the use cases of *Recently opened* take and give back (CFG-03).

use bb_core::document::EntryKind;
use bb_core::recently_opened::OpenedKind;
use bb_policy::Masked;
use serde::Serialize;

/// What the person opened last, as they see it.
pub struct RecentlyOpenedQuery {
    /// The secret of the session of the request.
    pub session_token: String,
}

/// The person opened an issue or a document.
pub struct NoteOpenedQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// An issue or a document.
    pub kind: OpenedKind,
    /// The key of the issue, or the address of the document in its project.
    pub target: String,
    /// The project of a document, by its short name or ID; none for an issue.
    pub project: Option<String>,
}

/// One thing the person opened, with the name to show and where it leads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OpenedView {
    /// An issue or a document.
    pub kind: OpenedKind,
    /// The issue's title, or the document's name.
    pub name: String,
    /// The key of the issue (`WEB-12`), or the address of the document in its project.
    pub address: String,
    /// The short name of the project: of an issue the part of its key before the dash, of a
    /// document the one its address stands under.
    pub short_name: String,
    /// A page or a file, for a document; none for an issue.
    pub document: Option<EntryKind>,
}

/// What the person opened last and may still see, the newest first. What they may no longer see is
/// not in it, and nothing says it was left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OpenedList {
    /// The things, the newest first.
    pub items: Vec<OpenedView>,
}

impl Masked for OpenedList {}
