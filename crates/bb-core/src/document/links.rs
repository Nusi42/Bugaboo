//! The links between documents and issues, and who follows a document (DOC-04, ISS-07, ADR-0051,
//! decisions 8 and 12).
//!
//! Two kinds of link: *Mentioned in*, which the server makes and takes away when the newest version
//! of a page names an issue or stops naming it, and a link by hand (*Link a document*, *Link an
//! issue*). A document and an issue may have one of each.

use jiff::Timestamp;

use crate::id::{DocumentId, IssueId, UserId};
use crate::personal::Entity;

/// The most issues the newest version of one page is linked to by naming them (*Mentioned in*,
/// ADR-0051, decision 8): the issues named after these stay chips without a link, so a page that
/// names thousands of issue IDs costs a bounded change on every save.
pub const MENTIONED_ISSUES_MAX: usize = 200;

/// The most links by hand one document has, so the list of its *Related issues* stays one read.
pub const LINKS_BY_HAND_MAX: usize = 200;

words! {
    /// How a document and an issue are linked (ADR-0051, decision 8).
    pub enum LinkKind {
        /// The newest version of the page names the issue (*Mentioned in*): the server makes and
        /// removes the link.
        MentionedIn => "mentioned-in",
        /// A person linked them (*Link a document*, *Link an issue*).
        ByHand => "by-hand",
    }
}

words_in_api!(
    LinkKind,
    "How a document and an issue are linked: the page names the issue, or a person linked them by hand."
);

words! {
    /// What a notification about a document says happened (ISS-07, ISS-05; ADR-0033, amendment
    /// 2026-12-04).
    pub enum DocumentNews {
        /// A new version was saved or uploaded.
        NewVersion => "new-version",
        /// It was renamed.
        Renamed => "renamed",
        /// It was moved to another folder.
        Moved => "moved",
        /// The person was mentioned in a new version of a page.
        Mentioned => "mentioned",
    }
}

words_in_api!(
    DocumentNews,
    "What happened to a document a notification is about: a new version, a new name, a new folder, or a mention of the person in a page."
);

/// One link between a document and an issue.
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct DocumentIssueLink {
    /// The document.
    #[not_personal]
    pub document: DocumentId,
    /// The issue.
    #[not_personal]
    pub issue: IssueId,
    /// Which kind of link.
    #[not_personal]
    pub kind: LinkKind,
    /// Who made a link by hand; none for a link of *Mentioned in*, which the server makes.
    #[personal(category = "identity", basis = "contract")]
    #[person(actor)]
    pub made_by: Option<UserId>,
    /// When it was made.
    #[not_personal]
    pub made_at: Timestamp,
}

/// A person who follows a document (ISS-07, ADR-0033, amendment 2026-12-04). It lives until the
/// person stops following, may no longer see the document, is removed, or the document is deleted
/// for good.
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct DocumentFollower {
    /// The document.
    #[not_personal]
    pub document: DocumentId,
    /// Who follows it.
    #[personal(category = "activity", basis = "legitimate_interests")]
    #[person(subject)]
    pub person: UserId,
    /// Since when.
    #[not_personal]
    pub since: Timestamp,
}

/// The issues the newest version of a page is linked to by naming them, from what it names in the
/// order it names them: each once, at most [`MENTIONED_ISSUES_MAX`].
#[must_use]
pub fn mentioned_issues(named: &[IssueId]) -> Vec<IssueId> {
    let mut linked: Vec<IssueId> = Vec::new();
    for issue in named {
        if linked.len() == MENTIONED_ISSUES_MAX {
            break;
        }
        if !linked.contains(issue) {
            linked.push(*issue);
        }
    }
    linked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::SequentialIds;

    #[test]
    fn doc_04_a_page_is_linked_to_each_issue_it_names_once_and_to_at_most_two_hundred() {
        let mut ids = SequentialIds::default();
        let issues: Vec<IssueId> = (0..MENTIONED_ISSUES_MAX + 5)
            .map(|_| IssueId::generate(&mut ids).unwrap())
            .collect();
        let mut named = vec![issues[1], issues[0], issues[1]];
        assert_eq!(mentioned_issues(&named), vec![issues[1], issues[0]]);
        named.extend(issues.iter().copied());
        let linked = mentioned_issues(&named);
        assert_eq!(linked.len(), MENTIONED_ISSUES_MAX);
        assert_eq!(&linked[..2], &[issues[1], issues[0]]);
        assert!(!linked.contains(&issues[MENTIONED_ISSUES_MAX + 4]));
    }
}
