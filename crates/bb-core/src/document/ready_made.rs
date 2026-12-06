//! The ready-made pages of the organization (DOC-06, ADR-0051, decision 9): the pages a new page may
//! start from. The four the organization starts with are data, written once here
//! ([`READY_MADE_PAGES`]); they are copied into the organization once, and from then on they are the
//! organization's own, changed, added and removed in *Organization settings › Work › Ready-made
//! pages*. A page made from one is a copy.

use jiff::Timestamp;

use crate::id::{ReadyMadePageId, UserId};
use crate::message::{self, MessageKey};
use crate::personal::Entity;

/// The most ready-made pages an organization keeps: *New page* offers them all in one list.
pub const READY_MADE_PAGES_MAX: usize = 100;

/// The part of a ready-made page that is edited under an edit lock: its text, as for a page
/// (ADR-0019, amendment 2026-12-04).
pub use super::PAGE_PART;

words! {
    /// The ready-made pages an organization starts with (M11-Q6).
    pub enum StartingPage {
        /// *Specification*: what to build and why.
        Specification => "specification",
        /// *Runbook*: how to run and mend a service.
        Runbook => "runbook",
        /// *Meeting notes*: who met, what was decided, what is to do.
        MeetingNotes => "meeting-notes",
        /// *Release checklist*: what to check before a release goes out.
        ReleaseChecklist => "release-checklist",
    }
    messages name = "ready-made."
}

impl StartingPage {
    /// The Markdown the page starts with, as a message of the catalog.
    #[must_use]
    pub const fn text(self) -> MessageKey {
        match self {
            Self::Specification => message::READY_MADE_SPECIFICATION_TEXT,
            Self::Runbook => message::READY_MADE_RUNBOOK_TEXT,
            Self::MeetingNotes => message::READY_MADE_MEETING_NOTES_TEXT,
            Self::ReleaseChecklist => message::READY_MADE_RELEASE_CHECKLIST_TEXT,
        }
    }
}

/// The ready-made pages an organization starts with, in their order: copied into the organization
/// once, at the first start (also of a server that existed before them).
pub const READY_MADE_PAGES: &[StartingPage] = StartingPage::ALL;

/// A ready-made page of the organization.
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct ReadyMadePage {
    /// The ID of the ready-made page: the record of its events and of its edit lock.
    #[not_personal]
    pub id: ReadyMadePageId,
    /// What it is called, unique among the ready-made pages. Free text that could name a person.
    #[personal(category = "content", basis = "contract")]
    pub name: String,
    /// Its Markdown. Content written by a person.
    #[personal(category = "content", basis = "contract")]
    pub text: String,
    /// Where it stands in the list, from 0.
    #[not_personal]
    pub position: i64,
    /// Who made it; Bugaboo itself made the four it starts with, as by nobody.
    #[personal(category = "identity", basis = "contract")]
    #[person(author)]
    pub made_by: Option<UserId>,
    /// When it was made.
    #[not_personal]
    pub made_at: Timestamp,
    /// Who changed it last; nobody while it is as Bugaboo made it.
    #[personal(category = "identity", basis = "contract")]
    #[person(actor)]
    pub changed_by: Option<UserId>,
    /// When it was changed last.
    #[not_personal]
    pub changed_at: Timestamp,
    /// Counts up with every change, for the check that nobody changed it meanwhile (ADR-0019).
    #[not_personal]
    pub version: i64,
}

/// The key of the one row of [`ReadyMadePagesMade`].
pub const READY_MADE_PAGES_MADE_KEY: i64 = 1;

/// The one row that says the ready-made pages the organization starts with were copied into it, so
/// they are copied once and never again: a page an administrator removed stays removed.
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct ReadyMadePagesMade {
    /// The key of the one row, always [`READY_MADE_PAGES_MADE_KEY`]: a second copy, also of a
    /// second server starting at the same moment, finds it taken.
    #[not_personal]
    pub key: i64,
    /// When they were copied.
    #[not_personal]
    pub made_at: Timestamp,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_06_the_organization_starts_with_four_ready_made_pages_each_with_a_text() {
        let names: Vec<&str> = READY_MADE_PAGES.iter().map(|page| page.code()).collect();
        assert_eq!(
            names,
            [
                "specification",
                "runbook",
                "meeting-notes",
                "release-checklist"
            ]
        );
        for page in READY_MADE_PAGES {
            assert!(!message::Message::from(page.text()).render().is_empty());
            assert!(!message::Message::from(page.name()).render().is_empty());
        }
    }
}
