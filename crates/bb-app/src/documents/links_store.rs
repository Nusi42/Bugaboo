//! The port of the links between documents and issues, the followers of documents and the
//! ready-made pages (DOC-04, DOC-06, ISS-07): what their use cases need from storage beyond the
//! document port. Reads take `&self`; writes run inside `record_change` with their event
//! (ARCH-EVENTS).

use std::future::Future;

use bb_core::document::Document;
use bb_core::document::links::{DocumentFollower, DocumentIssueLink, LinkKind};
use bb_core::document::ready_made::ReadyMadePage;
use bb_core::id::{DocumentId, IssueId, ReadyMadePageId, UserId};
use bb_core::issue::Issue;
use bb_core::readable_id::ReadableId;
use bb_core::version::Version;
use jiff::Timestamp;

use super::store::DocumentStore;
use crate::store_macros::{queries, reads, writes};

/// What the links, the follows and the ready-made pages need from storage.
pub trait DocumentLinkStore: DocumentStore + 'static {
    queries! {
        /// The links of a document, of both kinds.
        fn links_of_document(document: DocumentId) -> Vec<DocumentIssueLink>
            = links_of_document_in;
        /// The people who follow a document, in the order they started.
        fn document_followers(document: DocumentId) -> Vec<DocumentFollower>
            = document_followers_in;
        /// The ready-made pages of the organization, in their order.
        fn ready_made_pages() -> Vec<ReadyMadePage> = ready_made_pages_in;
        /// Whether the ready-made pages the organization starts with were copied into it.
        fn ready_made_pages_made() -> bool = ready_made_pages_made_in;
    }

    reads! {
        /// The documents linked to the issue that are not in the trash, newest first, those older
        /// than `before` when it is given, leaving out the first `skip`, at most `limit`: what the
        /// walk of an issue's *Documents* reads.
        fn documents_of_issue(
            issue: IssueId,
            before: Option<DocumentId>,
            skip: u64,
            limit: u64
        ) -> Vec<DocumentId>;
        /// The links between the issue and these documents, of both kinds.
        fn links_between(issue: IssueId, documents: Vec<DocumentId>) -> Vec<DocumentIssueLink>;
        /// The documents with these IDs, also those in the trash, in no order.
        fn documents_by_ids(ids: Vec<DocumentId>) -> Vec<Document>;
        /// The issues these readable IDs name, by the short name of a project now or before and the
        /// code of an issue now or before, each with the ID that names it; one statement for each
        /// kind of name however many IDs are asked (PERF-N1).
        fn issues_with_keys(keys: Vec<ReadableId>) -> Vec<(ReadableId, Issue)>;
    }

    writes! {
        /// Makes the issues the newest version of the page names its *Mentioned in* links, at
        /// `at`: the links of issues it no longer names go, the others stay as they were.
        fn set_mentioned_issues(document: DocumentId, issues: Vec<IssueId>, at: Timestamp) -> ();
        /// Adds a link; a link of the same kind between the two that is there already stays.
        fn insert_document_link(link: &DocumentIssueLink) -> ();
        /// Takes a link of one kind away; `false` when there was none.
        fn delete_document_link(document: DocumentId, issue: IssueId, kind: LinkKind) -> bool;
        /// Adds followers of a document; one who follows already stays as they are.
        fn add_document_followers(followers: &[DocumentFollower]) -> ();
        /// Takes a follower of a document away; `false` when the person did not follow.
        fn remove_document_follower(document: DocumentId, person: UserId) -> bool;
        /// Adds a ready-made page.
        fn insert_ready_made_page(page: &ReadyMadePage) -> ();
        /// Writes a change of a ready-made page, counts its version up, and says whether it was
        /// still at `version`.
        fn update_ready_made_page(page: &ReadyMadePage, version: Version) -> bool;
        /// Deletes a ready-made page that is still at `version`; `false` when it is not there or
        /// was changed since.
        fn delete_ready_made_page(id: ReadyMadePageId, version: Version) -> bool;
        /// Gives the ready-made pages the places of `order` (the first at 0), and nothing else.
        fn place_ready_made_pages(order: Vec<ReadyMadePageId>) -> ();
        /// Records that the ready-made pages the organization starts with were copied into it.
        fn mark_ready_made_pages_made(at: Timestamp) -> ();
    }
}
