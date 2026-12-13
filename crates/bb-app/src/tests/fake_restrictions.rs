//! The restriction part of the in-memory store (DOC-03).

use bb_core::document::{Document, Folder, FolderTree};
use bb_core::document_restriction::{DocumentSight, Restricted, Restriction};
use bb_core::id::{FolderId, GroupId, ProjectId};

use super::fake::{FakeError, FakeStore, Tx};
use crate::documents::RestrictionStore;

impl RestrictionStore for FakeStore {
    async fn restrictions_of_in(
        tx: &mut Tx,
        projects: Vec<ProjectId>,
    ) -> Result<Vec<Restriction>, FakeError> {
        Ok(tx
            .state
            .restrictions
            .iter()
            .filter(|each| projects.contains(&each.project))
            .cloned()
            .collect())
    }

    async fn folder_places_in(
        tx: &mut Tx,
        projects: Vec<ProjectId>,
    ) -> Result<FolderTree, FakeError> {
        Ok(tx
            .state
            .folders
            .iter()
            .filter(|each| projects.contains(&each.project))
            .map(|each| (each.id, each.parent))
            .collect())
    }

    async fn seen_child_folders_in(
        tx: &mut Tx,
        parent: Option<FolderId>,
        sight: DocumentSight,
    ) -> Result<Vec<Folder>, FakeError> {
        Ok(tx
            .state
            .folders
            .iter()
            .filter(|each| {
                each.parent == parent && each.deleted_at.is_none() && sight.sees_folder(each)
            })
            .cloned()
            .collect())
    }

    async fn seen_child_documents_in(
        tx: &mut Tx,
        folder: Option<FolderId>,
        sight: DocumentSight,
    ) -> Result<Vec<Document>, FakeError> {
        Ok(tx
            .state
            .documents
            .iter()
            .filter(|each| {
                each.folder == folder && each.deleted_at.is_none() && sight.sees_document(each)
            })
            .cloned()
            .collect())
    }

    async fn seen_trashed_folders_in(
        tx: &mut Tx,
        sight: DocumentSight,
        since: jiff::Timestamp,
        limit: u64,
    ) -> Result<Vec<Folder>, FakeError> {
        if let Ok(mut reads) = tx.state.trash_reads.lock() {
            reads.push(limit);
        }
        let mut found: Vec<Folder> = tx
            .state
            .folders
            .iter()
            .filter(|each| {
                each.deleted_with.is_none()
                    && each.deleted_at.is_some_and(|at| at >= since)
                    && sight.sees_folder(each)
            })
            .cloned()
            .collect();
        found.sort_by_key(|each| (std::cmp::Reverse(each.deleted_at), each.address.clone()));
        found.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        Ok(found)
    }

    async fn seen_trashed_documents_in(
        tx: &mut Tx,
        sight: DocumentSight,
        since: jiff::Timestamp,
        limit: u64,
    ) -> Result<Vec<Document>, FakeError> {
        if let Ok(mut reads) = tx.state.trash_reads.lock() {
            reads.push(limit);
        }
        let mut found: Vec<Document> = tx
            .state
            .documents
            .iter()
            .filter(|each| {
                each.deleted_with.is_none()
                    && each.deleted_at.is_some_and(|at| at >= since)
                    && sight.sees_document(each)
            })
            .cloned()
            .collect();
        found.sort_by_key(|each| (std::cmp::Reverse(each.deleted_at), each.address.clone()));
        found.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        Ok(found)
    }

    async fn seen_trashed_inside_in(
        tx: &mut Tx,
        sight: DocumentSight,
        folders: Vec<FolderId>,
    ) -> Result<Vec<(FolderId, bb_core::document::EntryKind, u64)>, FakeError> {
        let mut counts: std::collections::BTreeMap<(FolderId, bb_core::document::EntryKind), u64> =
            std::collections::BTreeMap::new();
        for each in &tx.state.documents {
            if let Some(with) = each.deleted_with.filter(|with| folders.contains(with))
                && sight.sees_document(each)
            {
                *counts.entry((with, each.kind)).or_default() += 1;
            }
        }
        Ok(counts
            .into_iter()
            .map(|((with, kind), count)| (with, kind, count))
            .collect())
    }

    async fn set_restriction(tx: &mut Tx, restriction: &Restriction) -> Result<(), FakeError> {
        tx.state
            .restrictions
            .retain(|each| each.on != restriction.on);
        tx.state.restrictions.push(restriction.clone());
        Ok(())
    }

    async fn remove_restriction(tx: &mut Tx, on: Restricted) -> Result<(), FakeError> {
        tx.state.restrictions.retain(|each| each.on != on);
        Ok(())
    }

    async fn groups_there(tx: &mut Tx, groups: Vec<GroupId>) -> Result<bool, FakeError> {
        Ok(groups
            .iter()
            .all(|group| tx.state.groups.iter().any(|each| each.id == *group)))
    }

    async fn group_restricts_documents(tx: &mut Tx, group: GroupId) -> Result<bool, FakeError> {
        Ok(tx
            .state
            .restrictions
            .iter()
            .any(|each| each.groups.contains(&group)))
    }
}
