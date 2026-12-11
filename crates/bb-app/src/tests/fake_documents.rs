//! The document part of the in-memory store (DOC-01, DOC-02).

use crate::search::SearchFailure;
use bb_core::document::{Document, DocumentAddress, DocumentVersion, FileLock, Folder, FolderTree};
use bb_core::document_restriction::DocumentSight;
use bb_core::document_search::{DocumentSearch, FoundEntry, HitPiece};
use bb_core::files::PreviewStatus;
use bb_core::id::{DocumentId, DocumentVersionId, FolderId, ProjectId, UserId};
use bb_core::security_log::Digest;
use bb_core::text_index::FileText;
use bb_core::version::{Version, next};
use jiff::Timestamp;

use super::fake::{FakeError, FakeStore, Tx};
use crate::documents::{DocumentStore, TreeOf};
use crate::keeping::OldCount;

impl DocumentStore for FakeStore {
    async fn folder_at_in(
        tx: &mut Tx,
        project: ProjectId,
        address: DocumentAddress,
    ) -> Result<Option<Folder>, FakeError> {
        Ok(tx
            .state
            .folders
            .iter()
            .find(|each| each.project == project && each.address == address)
            .cloned())
    }

    async fn document_at_in(
        tx: &mut Tx,
        project: ProjectId,
        address: DocumentAddress,
    ) -> Result<Option<Document>, FakeError> {
        Ok(tx
            .state
            .documents
            .iter()
            .find(|each| each.project == project && each.address == address)
            .cloned())
    }

    async fn folder_by_id_in(tx: &mut Tx, id: FolderId) -> Result<Option<Folder>, FakeError> {
        Ok(tx.state.folders.iter().find(|each| each.id == id).cloned())
    }

    async fn folders_by_ids_in(tx: &mut Tx, ids: Vec<FolderId>) -> Result<Vec<Folder>, FakeError> {
        Ok(tx
            .state
            .folders
            .iter()
            .filter(|each| ids.contains(&each.id))
            .cloned()
            .collect())
    }

    async fn document_by_id_in(tx: &mut Tx, id: DocumentId) -> Result<Option<Document>, FakeError> {
        Ok(tx
            .state
            .documents
            .iter()
            .find(|each| each.id == id)
            .cloned())
    }

    async fn child_folders_in(
        tx: &mut Tx,
        project: ProjectId,
        parent: Option<FolderId>,
    ) -> Result<Vec<Folder>, FakeError> {
        Ok(tx
            .state
            .folders
            .iter()
            .filter(|each| {
                each.project == project && each.parent == parent && each.deleted_at.is_none()
            })
            .cloned()
            .collect())
    }

    async fn child_documents_in(
        tx: &mut Tx,
        project: ProjectId,
        folder: Option<FolderId>,
    ) -> Result<Vec<Document>, FakeError> {
        Ok(tx
            .state
            .documents
            .iter()
            .filter(|each| {
                each.project == project && each.folder == folder && each.deleted_at.is_none()
            })
            .cloned()
            .collect())
    }

    async fn newest_version_in(
        tx: &mut Tx,
        document: DocumentId,
    ) -> Result<Option<DocumentVersion>, FakeError> {
        Ok(tx
            .state
            .document_versions
            .iter()
            .filter(|each| each.document == document)
            .max_by_key(|each| each.record_version)
            .cloned())
    }

    async fn document_version_in(
        tx: &mut Tx,
        id: DocumentVersionId,
    ) -> Result<Option<DocumentVersion>, FakeError> {
        Ok(tx
            .state
            .document_versions
            .iter()
            .find(|each| each.id == id)
            .cloned())
    }

    async fn folder_tree_in(tx: &mut Tx, project: ProjectId) -> Result<FolderTree, FakeError> {
        Ok(tx
            .state
            .folders
            .iter()
            .filter(|each| each.project == project && each.deleted_at.is_none())
            .map(|each| (each.id, each.parent))
            .collect())
    }

    async fn address_taken_in(
        tx: &mut Tx,
        project: ProjectId,
        address: DocumentAddress,
    ) -> Result<bool, FakeError> {
        Ok(tx
            .state
            .folders
            .iter()
            .any(|each| each.project == project && each.address == address)
            || tx
                .state
                .documents
                .iter()
                .any(|each| each.project == project && each.address == address))
    }

    async fn versions_of(
        &self,
        document: DocumentId,
        before: Option<i64>,
        limit: u64,
    ) -> Result<Vec<DocumentVersion>, FakeError> {
        Ok(self.read(|state| {
            let mut found: Vec<DocumentVersion> = state
                .document_versions
                .iter()
                .filter(|each| {
                    each.document == document && before.is_none_or(|end| each.record_version < end)
                })
                .cloned()
                .collect();
            found.sort_by_key(|each| std::cmp::Reverse(each.record_version));
            found.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
            found
        }))
    }

    async fn set_version_preview(
        &self,
        id: DocumentVersionId,
        state: PreviewStatus,
    ) -> Result<bool, FakeError> {
        let mut shared = self.lock();
        let found = shared
            .state
            .document_versions
            .iter_mut()
            .find(|each| each.id == id);
        Ok(found.map(|version| version.preview = state).is_some())
    }

    // The statements of the search are the store's, proved on both databases.
    async fn search_documents(
        &self,
        _search: &DocumentSearch,
    ) -> Result<Vec<FoundEntry>, SearchFailure> {
        Ok(Vec::new())
    }

    async fn pieces_of(
        &self,
        _hits: &[FoundEntry],
        _search: (&str, std::time::Instant),
    ) -> Result<Vec<HitPiece>, SearchFailure> {
        Ok(Vec::new())
    }

    async fn folders_above(
        &self,
        parents: Vec<FolderId>,
        tree: TreeOf,
        (sights, _began): (&[DocumentSight], std::time::Instant),
    ) -> Result<Vec<Folder>, SearchFailure> {
        let shared = self.lock();
        let seen = |id: FolderId| {
            shared.state.folders.iter().find(|each| {
                each.id == id
                    && (tree == TreeOf::WithTrashed || each.deleted_at.is_none())
                    && sights.iter().any(|sight| sight.sees_folder(each))
            })
        };
        let mut found: Vec<Folder> = Vec::new();
        let mut level = parents;
        while !level.is_empty() {
            let mut next = Vec::new();
            for id in level {
                if let Some(folder) = seen(id)
                    && !found.iter().any(|each| each.id == folder.id)
                {
                    next.extend(folder.parent);
                    found.push(folder.clone());
                }
            }
            level = next;
        }
        Ok(found)
    }

    async fn newest_files_without_text(&self) -> Result<Vec<Digest>, FakeError> {
        let shared = self.lock();
        let state = &shared.state;
        let mut missing: Vec<Digest> = state
            .documents
            .iter()
            .filter(|document| document.deleted_at.is_none())
            .filter_map(|document| {
                state
                    .document_versions
                    .iter()
                    .filter(|version| version.document == document.id)
                    .max_by_key(|version| version.record_version)
                    .and_then(|version| version.file)
            })
            .filter(|hash| !state.file_texts.iter().any(|text| text.hash == *hash))
            .collect();
        missing.sort_by_key(|hash| *hash.as_bytes());
        missing.dedup();
        Ok(missing)
    }

    async fn file_text(&self, hash: Digest) -> Result<Option<FileText>, FakeError> {
        Ok(self
            .lock()
            .state
            .file_texts
            .iter()
            .find(|each| each.hash == hash)
            .cloned())
    }

    async fn store_file_text(&self, text: &FileText) -> Result<(), FakeError> {
        let mut shared = self.lock();
        if !shared
            .state
            .file_texts
            .iter()
            .any(|each| each.hash == text.hash)
        {
            shared.state.file_texts.push(text.clone());
        }
        Ok(())
    }

    async fn purge_trashed_documents(
        &self,
        before: Timestamp,
        projects: &[(ProjectId, Option<Timestamp>)],
        limit: u64,
    ) -> Result<u64, FakeError> {
        let mut shared = self.lock();
        let state = &mut shared.state;
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        let named = |project: ProjectId| projects.iter().any(|(each, _)| *each == project);
        let old = |at: Option<Timestamp>| at.is_some_and(|at| at < before);
        let young = |document: &Document| {
            projects.iter().any(|(project, cutoff)| {
                *project == document.project
                    && cutoff.is_some_and(|cutoff| {
                        state
                            .document_versions
                            .iter()
                            .any(|each| each.document == document.id && each.saved_at >= cutoff)
                    })
            })
        };
        let documents: Vec<DocumentId> = state
            .documents
            .iter()
            .filter(|each| named(each.project) && old(each.deleted_at) && !young(each))
            .map(|each| each.id)
            .take(limit)
            .collect();
        let holding = |folder: FolderId| {
            state
                .documents
                .iter()
                .any(|each| each.folder == Some(folder) && !documents.contains(&each.id))
        };
        let folders: Vec<FolderId> = state
            .folders
            .iter()
            .filter(|each| named(each.project) && old(each.deleted_at) && !holding(each.id))
            .map(|each| each.id)
            .take(limit.saturating_sub(documents.len()))
            .collect();
        state
            .document_versions
            .retain(|each| !documents.contains(&each.document));
        state
            .file_locks
            .retain(|each| !documents.contains(&each.document));
        state.documents.retain(|each| !documents.contains(&each.id));
        state.folders.retain(|each| !folders.contains(&each.id));
        Ok((documents.len() + folders.len()) as u64)
    }

    async fn lock_documents(_tx: &mut Tx, _project: ProjectId) -> Result<(), FakeError> {
        Ok(())
    }

    async fn documents_outside_trash(tx: &mut Tx, project: ProjectId) -> Result<u64, FakeError> {
        Ok(tx
            .state
            .documents
            .iter()
            .filter(|each| each.project == project && each.deleted_at.is_none())
            .count() as u64)
    }

    async fn insert_folder(tx: &mut Tx, folder: &Folder) -> Result<(), FakeError> {
        tx.state.folders.push(folder.clone());
        Ok(())
    }

    async fn insert_document(tx: &mut Tx, document: &Document) -> Result<(), FakeError> {
        tx.state.documents.push(document.clone());
        Ok(())
    }

    async fn insert_document_version(
        tx: &mut Tx,
        version: &DocumentVersion,
    ) -> Result<(), FakeError> {
        let number = tx
            .state
            .document_versions
            .iter()
            .filter(|each| each.document == version.document)
            .map(|each| each.number)
            .max()
            .unwrap_or(0)
            + 1;
        tx.state.document_versions.push(DocumentVersion {
            number,
            ..version.clone()
        });
        Ok(())
    }

    async fn update_folder(
        tx: &mut Tx,
        folder: &Folder,
        version: Version,
    ) -> Result<bool, FakeError> {
        let Some(stored) = tx
            .state
            .folders
            .iter_mut()
            .find(|each| each.id == folder.id && each.version == version.get())
        else {
            return Ok(false);
        };
        *stored = Folder {
            version: next(version.get()),
            ..folder.clone()
        };
        Ok(true)
    }

    async fn update_document(
        tx: &mut Tx,
        document: &Document,
        version: Version,
    ) -> Result<bool, FakeError> {
        let Some(stored) = tx
            .state
            .documents
            .iter_mut()
            .find(|each| each.id == document.id && each.version == version.get())
        else {
            return Ok(false);
        };
        *stored = Document {
            version: next(version.get()),
            ..document.clone()
        };
        Ok(true)
    }

    async fn trash_with_folder(
        tx: &mut Tx,
        root: FolderId,
        inside: Vec<FolderId>,
        at: Timestamp,
    ) -> Result<(), FakeError> {
        for folder in &mut tx.state.folders {
            if inside.contains(&folder.id) && folder.deleted_at.is_none() {
                folder.deleted_at = Some(at);
                folder.deleted_with = Some(root);
                folder.version = next(folder.version);
            }
        }
        for document in &mut tx.state.documents {
            let held = document
                .folder
                .is_some_and(|folder| folder == root || inside.contains(&folder));
            if held && document.deleted_at.is_none() {
                document.deleted_at = Some(at);
                document.deleted_with = Some(root);
                document.version = next(document.version);
            }
        }
        Ok(())
    }

    async fn restore_with_folder(tx: &mut Tx, root: FolderId) -> Result<(), FakeError> {
        for folder in &mut tx.state.folders {
            if folder.deleted_with == Some(root) {
                folder.deleted_at = None;
                folder.deleted_with = None;
                folder.version = next(folder.version);
            }
        }
        for document in &mut tx.state.documents {
            if document.deleted_with == Some(root) {
                document.deleted_at = None;
                document.deleted_with = None;
                document.version = next(document.version);
            }
        }
        Ok(())
    }

    async fn file_locks_of_in(
        tx: &mut Tx,
        documents: Vec<DocumentId>,
    ) -> Result<Vec<FileLock>, FakeError> {
        Ok(tx
            .state
            .file_locks
            .iter()
            .filter(|each| documents.contains(&each.document))
            .cloned()
            .collect())
    }

    async fn file_lock_in(
        tx: &mut Tx,
        document: DocumentId,
    ) -> Result<Option<FileLock>, FakeError> {
        Ok(tx
            .state
            .file_locks
            .iter()
            .find(|each| each.document == document)
            .cloned())
    }

    async fn version_numbered_in(
        tx: &mut Tx,
        document: DocumentId,
        number: i64,
    ) -> Result<Option<DocumentVersion>, FakeError> {
        Ok(tx
            .state
            .document_versions
            .iter()
            .find(|each| each.document == document && each.number == number)
            .cloned())
    }

    async fn projects_with_trashed_documents(
        &self,
        before: Timestamp,
    ) -> Result<Vec<ProjectId>, FakeError> {
        let shared = self.lock();
        let old = |at: Option<Timestamp>| at.is_some_and(|at| at < before);
        let state = &shared.state;
        let mut projects: Vec<ProjectId> = state
            .documents
            .iter()
            .filter(|each| old(each.deleted_at))
            .map(|each| each.project)
            .chain(
                state
                    .folders
                    .iter()
                    .filter(|each| old(each.deleted_at))
                    .map(|each| each.project),
            )
            .collect();
        projects.sort();
        projects.dedup();
        Ok(projects)
    }

    async fn file_locks_over(
        &self,
        now: Timestamp,
        limit: u64,
    ) -> Result<Vec<FileLock>, FakeError> {
        Ok(self
            .lock()
            .state
            .file_locks
            .iter()
            .filter(|each| each.is_over(now))
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .cloned()
            .collect())
    }

    async fn old_documents(
        &self,
        sight: &DocumentSight,
        before: Timestamp,
    ) -> Result<Vec<OldCount>, FakeError> {
        let shared = self.lock();
        Ok(counted(
            old_of(&shared.state, sight, before, None)
                .iter()
                .map(|document| document.made_by),
        ))
    }

    async fn files_locked_by_others(
        tx: &mut Tx,
        folders: Vec<FolderId>,
        person: UserId,
    ) -> Result<u64, FakeError> {
        let state = &tx.state;
        Ok(state
            .file_locks
            .iter()
            .filter(|lock| {
                lock.holder != person
                    && state.documents.iter().any(|document| {
                        document.id == lock.document
                            && document
                                .folder
                                .is_some_and(|folder| folders.contains(&folder))
                    })
            })
            .count() as u64)
    }

    async fn insert_file_lock(tx: &mut Tx, lock: &FileLock) -> Result<bool, FakeError> {
        if tx
            .state
            .file_locks
            .iter()
            .any(|each| each.document == lock.document)
        {
            return Ok(false);
        }
        tx.state.file_locks.push(lock.clone());
        Ok(true)
    }

    async fn delete_file_lock(tx: &mut Tx, document: DocumentId) -> Result<bool, FakeError> {
        let before = tx.state.file_locks.len();
        tx.state.file_locks.retain(|each| each.document != document);
        Ok(tx.state.file_locks.len() < before)
    }

    async fn end_file_locks_of(tx: &mut Tx, person: UserId) -> Result<Vec<FileLock>, FakeError> {
        let (ended, kept) = tx
            .state
            .file_locks
            .drain(..)
            .partition(|each| each.holder == person);
        tx.state.file_locks = kept;
        Ok(ended)
    }

    async fn delete_document_version(
        tx: &mut Tx,
        version: &DocumentVersion,
    ) -> Result<bool, FakeError> {
        let before = tx.state.document_versions.len();
        tx.state
            .document_versions
            .retain(|each| each.id != version.id);
        Ok(tx.state.document_versions.len() < before)
    }

    async fn delete_old_documents(
        tx: &mut Tx,
        sight: &DocumentSight,
        before: Timestamp,
        person: Option<UserId>,
        limit: u64,
    ) -> Result<Vec<OldCount>, FakeError> {
        let gone: Vec<Document> = old_of(&tx.state, sight, before, person)
            .into_iter()
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .collect();
        let ids: Vec<DocumentId> = gone.iter().map(|document| document.id).collect();
        let state = &mut tx.state;
        state
            .document_versions
            .retain(|each| !ids.contains(&each.document));
        state
            .file_locks
            .retain(|each| !ids.contains(&each.document));
        state.documents.retain(|each| !ids.contains(&each.id));
        Ok(counted(gone.iter().map(|document| document.made_by)))
    }
}

/// The documents of the project of `sight` that its reader sees whose newest version was saved
/// before `before`, of `person` when one is given.
fn old_of(
    state: &super::fake::State,
    sight: &DocumentSight,
    before: Timestamp,
    person: Option<UserId>,
) -> Vec<Document> {
    state
        .documents
        .iter()
        .filter(|document| {
            sight.sees_document(document)
                && document.changed_at < before
                && person.is_none_or(|person| document.made_by == person)
                && !state
                    .document_versions
                    .iter()
                    .any(|each| each.document == document.id && each.saved_at >= before)
        })
        .cloned()
        .collect()
}

/// How many of each person.
fn counted(people: impl Iterator<Item = UserId>) -> Vec<OldCount> {
    let mut counts: std::collections::BTreeMap<UserId, u64> = std::collections::BTreeMap::new();
    for person in people {
        *counts.entry(person).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(person, count)| OldCount { person, count })
        .collect()
}
