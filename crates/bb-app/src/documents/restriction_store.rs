//! The port of restricted folders and documents (DOC-03, ADR-0051, decisions 6 and 7): the
//! restrictions of a project, where every folder sits for the rule of sight, the reads of a folder
//! through the one condition of sight, and the writes of a restriction.

use std::future::Future;

use jiff::Timestamp;

use bb_core::document::{Document, EntryKind, Folder, FolderTree};
use bb_core::document_restriction::{DocumentSight, Restricted, Restriction};
use bb_core::id::{FolderId, GroupId, ProjectId};

use crate::store_macros::{queries, writes};

/// What the rule of sight of documents and the restriction of a folder or a document need from
/// storage.
pub trait RestrictionStore: super::DocumentStore {
    queries! {
        /// The restricted folders and documents of the projects, each with its groups and its
        /// project, those in the trash too: one read for one project or for many.
        fn restrictions_of(projects: Vec<ProjectId>) -> Vec<Restriction> = restrictions_of_in;
        /// Where every folder of the projects sits, those in the trash too: what a restriction
        /// above a folder or document is found by.
        fn folder_places(projects: Vec<ProjectId>) -> FolderTree = folder_places_in;
        /// The folders of the project directly in `parent` (none: at the top), not in the trash,
        /// that `sight` lets the reader see.
        fn seen_child_folders(parent: Option<FolderId>, sight: DocumentSight) -> Vec<Folder>
            = seen_child_folders_in;
        /// The documents of the project directly in `folder` (none: at the top), not in the trash,
        /// that `sight` lets the reader see.
        fn seen_child_documents(folder: Option<FolderId>, sight: DocumentSight) -> Vec<Document>
            = seen_child_documents_in;
        /// The folders of the project that were deleted on their own and are in the trash since
        /// `since` or later, that `sight` lets the reader see: the newest `limit` of them, newest first.
        fn seen_trashed_folders(sight: DocumentSight, since: Timestamp, limit: u64) -> Vec<Folder>
            = seen_trashed_folders_in;
        /// The documents of the project that were deleted on their own and are in the trash since
        /// `since` or later, that `sight` lets the reader see: the newest `limit` of them, newest first.
        fn seen_trashed_documents(sight: DocumentSight, since: Timestamp, limit: u64) -> Vec<Document>
            = seen_trashed_documents_in;
        /// How many documents of each kind went into the trash with each of the `folders`, as far as
        /// `sight` lets the reader see them: (the folder, the kind, the count); a folder with none is
        /// left out.
        fn seen_trashed_inside(sight: DocumentSight, folders: Vec<FolderId>) -> Vec<(FolderId, EntryKind, u64)>
            = seen_trashed_inside_in;
    }

    writes! {
        /// Restricts a folder or a document to the groups of `restriction`, in place of what it
        /// was restricted to before.
        fn set_restriction(restriction: &Restriction) -> ();
        /// Takes the restriction of a folder or a document away.
        fn remove_restriction(on: Restricted) -> ();
        /// Whether every one of the groups is there (none was deleted).
        fn groups_there(groups: Vec<GroupId>) -> bool;
        /// Whether the group restricts a folder or a document.
        fn group_restricts_documents(group: GroupId) -> bool;
    }
}
