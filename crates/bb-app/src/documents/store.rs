//! The port of the document use cases: what they need from storage beyond the files port.
//!
//! Like the other ports, reads take `&self` and **writes** are associated functions that run inside
//! `record_change`, so a change and its domain event are committed together (ARCH-EVENTS).

use std::future::Future;

use bb_core::document::{Document, DocumentAddress, DocumentVersion, FileLock, Folder, FolderTree};
use bb_core::document_restriction::DocumentSight;
use bb_core::document_search::{DocumentSearch, FoundEntry, HitPiece};
use bb_core::files::PreviewStatus;
use bb_core::id::{DocumentId, DocumentVersionId, FolderId, ProjectId, UserId};
use bb_core::security_log::Digest;
use bb_core::text_index::FileText;
use bb_core::version::Version;
use jiff::Timestamp;

use crate::files::AttachmentStore;
use crate::keeping::OldCount;
use crate::search::SearchFailure;
use crate::store_macros::{queries, reads, writes};

/// Which folders the way up from an entry goes through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeOf {
    /// The folders that are not in the trash: the way of a hit of a search.
    Live,
    /// Every folder, the trashed ones too: where an entry of the trash stood.
    WithTrashed,
}

/// What the document use cases need from storage.
pub trait DocumentStore: AttachmentStore + 'static {
    /// The folders and documents the reader sees that have every word of the search, at most its
    /// limit of each kind after its cursor, each kind in its order (DOC-05), within the time of a
    /// search.
    fn search_documents(
        &self,
        search: &DocumentSearch,
    ) -> impl Future<Output = Result<Vec<FoundEntry>, SearchFailure>> + Send;

    /// The folders above `parents`, up to the top or to the first one the reader of `sights` may not
    /// see, which is left out with everything above it: the paths of the hits of a search and of the
    /// entries of the trash. `tree` says whether a folder in the trash counts. One
    /// statement for each level, whatever the number of hits, within what is left of the time of
    /// the search that began at `began`.
    fn folders_above(
        &self,
        parents: Vec<FolderId>,
        tree: TreeOf,
        sight: (&[DocumentSight], std::time::Instant),
    ) -> impl Future<Output = Result<Vec<Folder>, SearchFailure>> + Send;

    /// Where each hit was found and the words around the first word of the search, read only for
    /// these hits and only around that word, within what is left of the time of the search that
    /// began at the moment given with its words.
    fn pieces_of(
        &self,
        hits: &[FoundEntry],
        search: (&str, std::time::Instant),
    ) -> impl Future<Output = Result<Vec<HitPiece>, SearchFailure>> + Send;

    queries! {
        /// The folder of the project at this address, also one in the trash.
        fn folder_at(project: ProjectId, address: DocumentAddress) -> Option<Folder> = folder_at_in;
        /// The document of the project at this address, also one in the trash.
        fn document_at(project: ProjectId, address: DocumentAddress) -> Option<Document>
            = document_at_in;
        /// The folder with this ID, also one in the trash.
        fn folder_by_id(id: FolderId) -> Option<Folder> = folder_by_id_in;
        /// The document with this ID, also one in the trash.
        fn document_by_id(id: DocumentId) -> Option<Document> = document_by_id_in;
        /// The folders with these IDs that there are, also ones in the trash, in one read (a few dozen at most).
        fn folders_by_ids(ids: Vec<FolderId>) -> Vec<Folder> = folders_by_ids_in;
        /// The newest version of the document.
        fn newest_version(document: DocumentId) -> Option<DocumentVersion> = newest_version_in;
        /// The version with this ID.
        fn document_version(id: DocumentVersionId) -> Option<DocumentVersion>
            = document_version_in;
        /// Where every folder of the project that is not in the trash sits.
        fn folder_tree(project: ProjectId) -> FolderTree = folder_tree_in;
        /// Whether a folder or a document of the project has the address, also one in the trash.
        fn address_taken(project: ProjectId, address: DocumentAddress) -> bool
            = address_taken_in;
        /// The lock for editing of the file, while one holds.
        fn file_lock(document: DocumentId) -> Option<FileLock> = file_lock_in;
        /// The locks for editing of the files `documents`, those that hold.
        fn file_locks_of(documents: Vec<DocumentId>) -> Vec<FileLock> = file_locks_of_in;
        /// The version of the document with this number.
        fn version_numbered(document: DocumentId, number: i64) -> Option<DocumentVersion>
            = version_numbered_in;
    }

    reads! {
        /// The versions of the document, newest first, those before the one of the version of
        /// the document `before` when it is given, at most `limit`.
        fn versions_of(
            document: DocumentId,
            before: Option<i64>,
            limit: u64
        ) -> Vec<DocumentVersion>;
        /// Says where the preview of the file of a version is; `false` when the version is not
        /// there.
        fn set_version_preview(id: DocumentVersionId, state: PreviewStatus) -> bool;
        /// Deletes for good the folders and documents of the projects of `projects` that went
        /// into the trash before `before` (they cannot be restored any more), with the versions of
        /// the documents, at most `limit` of each, and says how many folders and documents went. A
        /// document of a project named with a cutoff stays while a version of it was saved at or
        /// after it (the keep period of the project's documents), and a folder stays while a
        /// document is in it (ADR-0045, amendment 2026-12-04).
        fn purge_trashed_documents(
            before: Timestamp,
            projects: &[(ProjectId, Option<Timestamp>)],
            limit: u64
        ) -> u64;
        /// The projects that have a folder or a document that went into the trash before
        /// `before`: those the purge of the trash looks at, with their keep periods.
        fn projects_with_trashed_documents(before: Timestamp) -> Vec<ProjectId>;
        /// The stored contents of the newest versions of documents outside the trash that have no
        /// text read from them yet, each once.
        fn newest_files_without_text() -> Vec<Digest>;
        /// The text read from a stored content for search, if it was read.
        fn file_text(hash: Digest) -> Option<FileText>;
        /// Keeps the text read from a stored content (a second reading of the same content keeps
        /// the first), and makes the row of the index of that content, in one change.
        fn store_file_text(text: &FileText) -> ();
        /// The file locks that are over at `now` (`FileLock::is_over`), at most `limit`: those the
        /// daily job ends.
        fn file_locks_over(now: Timestamp, limit: u64) -> Vec<FileLock>;
        /// How many documents of the project of `sight` that its reader sees each person made whose
        /// newest version was saved before `before`, by person: what *Delete them* counts for the
        /// documents of a project.
        fn old_documents(sight: &DocumentSight, before: Timestamp) -> Vec<OldCount>;
    }

    writes! {
        /// Holds the documents of a project until the change ends: two changes of one project are
        /// judged one after the other on what is stored, so two cannot both take a name, the last
        /// place of a folder or of the project, or a folder that is moved into itself.
        fn lock_documents(project: ProjectId) -> ();
        /// The folders of the project directly in `parent` (none: at the top), not in the trash,
        /// whoever sees them: what the names and the room of a place are judged on, inside the
        /// change (a list for a reader goes through `RestrictionStore::seen_child_folders`).
        fn child_folders_in(project: ProjectId, parent: Option<FolderId>) -> Vec<Folder>;
        /// The documents of the project directly in `folder` (none: at the top), not in the trash,
        /// whoever sees them, as [`Self::child_folders_in`].
        fn child_documents_in(project: ProjectId, folder: Option<FolderId>) -> Vec<Document>;
        /// How many documents of the project are not in the trash.
        fn documents_outside_trash(project: ProjectId) -> u64;
        /// Adds a folder.
        fn insert_folder(folder: &Folder) -> ();
        /// Adds a document.
        fn insert_document(document: &Document) -> ();
        /// Adds a version of a document with the next number of its document, one more than the
        /// highest number it ever had, so a number is never given twice; the number of `version`
        /// is not read. Inside the change that counts the document up, so two changes cannot get
        /// one number.
        fn insert_document_version(version: &DocumentVersion) -> ();
        /// Writes a change of a folder, counts its version up, and says whether it was still at
        /// `version`.
        fn update_folder(folder: &Folder, version: Version) -> bool;
        /// Writes a change of a document, counts its version up, and says whether it was still at
        /// `version`.
        fn update_document(document: &Document, version: Version) -> bool;
        /// Puts the folders `inside` and the documents in them or in `root` that are not in the
        /// trash yet into the trash with `root`, at `at`, and counts their versions up.
        fn trash_with_folder(root: FolderId, inside: Vec<FolderId>, at: Timestamp) -> ();
        /// Takes out of the trash what went in with `root`, and counts its versions up.
        fn restore_with_folder(root: FolderId) -> ();
        /// How many files in the folders `folders` are locked by somebody else than `person`: a
        /// folder with such a file is not deleted.
        fn files_locked_by_others(folders: Vec<FolderId>, person: UserId) -> u64;
        /// Adds the lock for editing of a file; `false` when the file has one already.
        fn insert_file_lock(lock: &FileLock) -> bool;
        /// Deletes the lock for editing of the file; `false` when it had none.
        fn delete_file_lock(document: DocumentId) -> bool;
        /// The file locks `person` holds, deleted: what *Switch off* ends.
        fn end_file_locks_of(person: UserId) -> Vec<FileLock>;
        /// Deletes one version of a document for good, with the copies of what it held (its text,
        /// file, file name and change note) in the changes of the events about the document
        /// (ADR-0045, decision 4); `false` when it was not there.
        fn delete_document_version(version: &DocumentVersion) -> bool;
        /// One step of *Delete them* for the documents of the project of `sight` that its reader
        /// sees: deletes at most `limit` documents whose newest version was saved before `before`,
        /// made by `person` or by anybody, with their versions, their file locks and the events
        /// about them; how many of whose went.
        fn delete_old_documents(
            sight: &DocumentSight,
            before: Timestamp,
            person: Option<UserId>,
            limit: u64
        ) -> Vec<OldCount>;
    }
}
