//! *Recently opened* (CFG-03, ADR-0050, decision 6): the last issues and documents a person opened,
//! kept for them on the server so the list follows them from one device to the next. It is the
//! person's own: nobody else reads it, it holds the last few only, and it goes at *Remove a person*.

use jiff::Timestamp;

use crate::id::{EntityId, UserId};
use crate::personal::Entity;

/// The most issues and documents *Recently opened* keeps for a person: the oldest falls out when an
/// eleventh is opened.
pub const RECENTLY_OPENED_MOST: usize = 10;

words! {
    /// What a person opened.
    pub enum OpenedKind {
        /// An issue.
        Issue => "issue",
        /// A page or a file of the documents of a project.
        Document => "document",
    }
}

words_in_api!(OpenedKind, "What a person opened: an issue or a document.");

/// One thing a person opened, among the last few they did: a person holds at most ten rows, and no event or
/// outbox row is written for an open, so these rows are the only record of it. A row lives until it falls out of the last
/// ten (the eleventh thing opened takes its place), until its issue or document is deleted for good, or until the
/// person is removed; one for a thing that is gone or not seen any more is left out of every answer.
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct Opened {
    /// Whose list it is.
    #[personal(category = "identity", basis = "contract")]
    #[person(holder)]
    pub person: UserId,
    /// What it is.
    #[personal(category = "activity", basis = "contract")]
    pub kind: OpenedKind,
    /// The issue or document, never a person.
    #[personal(category = "activity", basis = "contract")]
    #[names_no_person]
    pub target: EntityId,
    /// When the person opened it last.
    #[personal(category = "activity", basis = "contract")]
    pub opened_at: Timestamp,
}
