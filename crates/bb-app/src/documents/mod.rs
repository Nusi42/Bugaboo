//! The documents of a project (DOC-01, DOC-02, DOC-07, DOC-08, ADR-0051): folders nested to any
//! depth, pages written in Bugaboo and uploaded files, each document with its versions; making,
//! renaming and moving inside the project, saving a page under its edit lock, uploading a file or
//! a new version of one, deleting into the trash and restoring.
//!
//! The records, their limits and the rules of the tree are `bb_core::document`; the use cases
//! depend on storage only through the ports [`DocumentStore`] (`store.rs`) and [`RestrictionStore`]
//! (`restriction_store.rs`). Every read and change asks the one rule of sight of `bb-policy`
//! through `place.rs`; a folder or a document may be *Restricted* to chosen groups (`restrict.rs`).

mod change_plan;
mod create;
mod file_lock;
mod files;
mod follow;
mod glance;
mod keeping;
mod links;
mod links_store;
mod page;
mod place;
mod read;
mod ready_made;
mod restrict;
mod restriction_store;
mod search;
mod spot;
mod store;
mod text;
mod trash;
mod types;
mod versions;
mod write;

pub use create::create_document;
pub use file_lock::{ask_to_finish_file, lock_file, unlock_file};
pub use files::{finish_document_upload, start_document_upload};
pub use follow::{FollowDocument, follow_document, unfollow_document};
pub(crate) use glance::Sights;
pub use keeping::PURGE_PROJECTS;
pub use links::{
    DocumentIssuesQuery, IssueDocuments, IssueDocumentsQuery, LinkDocument, LinkedDocument,
    RelatedIssue, RelatedIssues, document_issues, issue_documents, link_document, unlink_document,
};
pub use links_store::DocumentLinkStore;
pub use page::save_page;
pub(crate) use place::{Entry, Reached};
pub use read::{document, document_versions, documents};
pub(crate) use ready_made::member as ready_made_member;
pub use ready_made::{
    ChangeReadyMadePage, CreateReadyMadePage, CreateReadyMadePages, DeleteReadyMadePage,
    ReadyMadePageQuery, ReadyMadePageView, ReadyMadePages, ReadyMadePagesQuery, SaveReadyMadePage,
    change_ready_made_page, create_ready_made_page, create_ready_made_pages,
    delete_ready_made_page, ready_made_page, ready_made_pages, save_ready_made_page,
};
pub use restrict::restrict_document;
pub use restriction_store::RestrictionStore;
pub use search::search_documents;
pub use store::{DocumentStore, TreeOf};
pub use text::queue_missing_texts;
pub use trash::documents_trash;
pub use types::*;
pub use versions::{compare_versions, delete_version, restore_version};
pub(crate) use write::member;
pub use write::{change_document, delete_document, restore_document};
