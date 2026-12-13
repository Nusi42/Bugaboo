//! The adapter of the port of restricted folders and documents (`bb_app::documents::RestrictionStore`,
//! DOC-03, ADR-0051, decisions 6 and 7).
//!
//! The rule of sight of a project reads two statements, its restrictions and their groups, and
//! where its folders sit only when one is restricted (`bb-app`); a folder's read is still two
//! statements, each with the one condition of sight (`document_sight.rs`), however many folders are
//! restricted or hidden (PERF-N1).

use std::collections::{BTreeMap, BTreeSet};

use bb_app::documents::RestrictionStore;
use bb_core::document::{Document, EntryKind, Folder, FolderTree};
use bb_core::document_restriction::{DocumentSight, Restricted, Restriction};
use bb_core::id::{DocumentId, FolderId, GroupId, ProjectId};
use jiff::Timestamp;
use sea_query::{Cond, Expr, ExprTrait as _, Query};

use crate::auth::AuthStorage;
use crate::db::{Row, StoredId, Transaction};
use crate::document_sight::{document_sight_condition, folder_sight_condition};
use crate::documents::{
    Trashed, child_documents_where, child_folders_where, folder_places, trashed_documents_where,
    trashed_folders_where, trashed_inside,
};
use crate::error::StoreError;
use crate::schema::{GroupRow, RestrictionGroupRow, RestrictionRow};

/// What a row of the restrictions or of their groups is on.
fn restricted(
    row: &Row,
    folder: impl sea_query::Iden + Copy,
    document: impl sea_query::Iden + Copy,
) -> Result<Restricted, StoreError> {
    match (
        row.optional_id::<FolderId>(folder)?,
        row.optional_id::<DocumentId>(document)?,
    ) {
        (Some(folder), None) => Ok(Restricted::Folder(folder)),
        (None, Some(document)) => Ok(Restricted::Document(document)),
        _ => Err(StoreError::Corrupt("what a restriction is on")),
    }
}

/// The folder and document columns of a row on `on`.
fn on_values(on: Restricted) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    (
        on.folder().map(StoredId::stored),
        on.document().map(StoredId::stored),
    )
}

/// The condition that a row of `table` is on `on`.
fn is_on<T>(folder: T, document: T, on: Restricted) -> Cond
where
    T: sea_query::Iden + Copy + 'static,
{
    match on {
        Restricted::Folder(id) => Cond::all().add(Expr::col(folder).eq(id.stored())),
        Restricted::Document(id) => Cond::all().add(Expr::col(document).eq(id.stored())),
    }
}

impl RestrictionStore for AuthStorage {
    async fn restrictions_of_in(
        transaction: &mut Transaction,
        projects: Vec<ProjectId>,
    ) -> Result<Vec<Restriction>, StoreError> {
        if projects.is_empty() {
            return Ok(Vec::new());
        }
        let mut select = Query::select();
        select
            .columns([
                RestrictionRow::Project,
                RestrictionRow::Folder,
                RestrictionRow::Document,
                RestrictionRow::KeptFromAi,
            ])
            .from(RestrictionRow::Table)
            .and_where(
                Expr::col(RestrictionRow::Project)
                    .is_in(projects.iter().map(|project| project.stored())),
            );
        let mut found: BTreeMap<Restricted, (ProjectId, bool)> = BTreeMap::new();
        for row in transaction.fetch_all(&select).await? {
            let on = restricted(&row, RestrictionRow::Folder, RestrictionRow::Document)?;
            found.insert(
                on,
                (
                    row.id::<ProjectId>(RestrictionRow::Project)?,
                    row.get::<bool>(RestrictionRow::KeptFromAi)?,
                ),
            );
        }
        if found.is_empty() {
            return Ok(Vec::new());
        }
        let folders: Vec<Vec<u8>> = found
            .keys()
            .filter_map(|on| on.folder().map(StoredId::stored))
            .collect();
        let documents: Vec<Vec<u8>> = found
            .keys()
            .filter_map(|on| on.document().map(StoredId::stored))
            .collect();
        let mut groups = Query::select();
        groups
            .columns([
                RestrictionGroupRow::Folder,
                RestrictionGroupRow::Document,
                RestrictionGroupRow::Group,
            ])
            .from(RestrictionGroupRow::Table)
            .cond_where(
                Cond::any()
                    .add(Expr::col(RestrictionGroupRow::Folder).is_in(folders))
                    .add(Expr::col(RestrictionGroupRow::Document).is_in(documents)),
            );
        let mut of: BTreeMap<Restricted, BTreeSet<GroupId>> = BTreeMap::new();
        for row in transaction.fetch_all(&groups).await? {
            let on = restricted(
                &row,
                RestrictionGroupRow::Folder,
                RestrictionGroupRow::Document,
            )?;
            of.entry(on)
                .or_default()
                .insert(row.id::<GroupId>(RestrictionGroupRow::Group)?);
        }
        found
            .into_iter()
            .map(|(on, (project, kept_from_ai))| {
                let groups = of
                    .remove(&on)
                    .ok_or(StoreError::Corrupt("a restriction without groups"))?;
                Ok(Restriction {
                    on,
                    project,
                    groups,
                    kept_from_ai,
                })
            })
            .collect()
    }

    async fn folder_places_in(
        transaction: &mut Transaction,
        projects: Vec<ProjectId>,
    ) -> Result<FolderTree, StoreError> {
        folder_places(transaction, &projects, Trashed::Kept).await
    }

    async fn seen_child_folders_in(
        transaction: &mut Transaction,
        parent: Option<FolderId>,
        sight: DocumentSight,
    ) -> Result<Vec<Folder>, StoreError> {
        let seen = folder_sight_condition(std::slice::from_ref(&sight));
        child_folders_where(transaction, parent, seen).await
    }

    async fn seen_child_documents_in(
        transaction: &mut Transaction,
        folder: Option<FolderId>,
        sight: DocumentSight,
    ) -> Result<Vec<Document>, StoreError> {
        let seen = document_sight_condition(std::slice::from_ref(&sight));
        child_documents_where(transaction, folder, seen).await
    }

    async fn seen_trashed_folders_in(
        transaction: &mut Transaction,
        sight: DocumentSight,
        since: Timestamp,
        limit: u64,
    ) -> Result<Vec<Folder>, StoreError> {
        let seen = folder_sight_condition(std::slice::from_ref(&sight));
        trashed_folders_where(transaction, seen, since, limit).await
    }

    async fn seen_trashed_documents_in(
        transaction: &mut Transaction,
        sight: DocumentSight,
        since: Timestamp,
        limit: u64,
    ) -> Result<Vec<Document>, StoreError> {
        let seen = document_sight_condition(std::slice::from_ref(&sight));
        trashed_documents_where(transaction, seen, since, limit).await
    }

    async fn seen_trashed_inside_in(
        transaction: &mut Transaction,
        sight: DocumentSight,
        folders: Vec<FolderId>,
    ) -> Result<Vec<(FolderId, EntryKind, u64)>, StoreError> {
        let seen = document_sight_condition(std::slice::from_ref(&sight));
        trashed_inside(transaction, seen, &folders).await
    }

    async fn set_restriction(
        transaction: &mut Transaction,
        restriction: &Restriction,
    ) -> Result<(), StoreError> {
        Self::remove_restriction(transaction, restriction.on).await?;
        let (folder, document) = on_values(restriction.on);
        let mut insert = Query::insert();
        insert
            .into_table(RestrictionRow::Table)
            .columns([
                RestrictionRow::Project,
                RestrictionRow::Folder,
                RestrictionRow::Document,
                RestrictionRow::KeptFromAi,
            ])
            .values([
                Expr::val(restriction.project.stored()),
                Expr::val(folder.clone()),
                Expr::val(document.clone()),
                Expr::val(restriction.kept_from_ai),
            ])
            .map_err(|_| StoreError::Corrupt("a restriction"))?;
        transaction.execute(&insert).await?;
        let mut groups = Query::insert();
        groups.into_table(RestrictionGroupRow::Table).columns([
            RestrictionGroupRow::Folder,
            RestrictionGroupRow::Document,
            RestrictionGroupRow::Group,
        ]);
        for group in &restriction.groups {
            groups
                .values([
                    Expr::val(folder.clone()),
                    Expr::val(document.clone()),
                    Expr::val(group.stored()),
                ])
                .map_err(|_| StoreError::Corrupt("a group of a restriction"))?;
        }
        transaction.execute(&groups).await?;
        Ok(())
    }

    async fn remove_restriction(
        transaction: &mut Transaction,
        on: Restricted,
    ) -> Result<(), StoreError> {
        let mut groups = Query::delete();
        groups
            .from_table(RestrictionGroupRow::Table)
            .cond_where(is_on(
                RestrictionGroupRow::Folder,
                RestrictionGroupRow::Document,
                on,
            ));
        transaction.execute(&groups).await?;
        let mut row = Query::delete();
        row.from_table(RestrictionRow::Table).cond_where(is_on(
            RestrictionRow::Folder,
            RestrictionRow::Document,
            on,
        ));
        transaction.execute(&row).await?;
        Ok(())
    }

    async fn groups_there(
        transaction: &mut Transaction,
        groups: Vec<GroupId>,
    ) -> Result<bool, StoreError> {
        let wanted = groups.len();
        let mut select = Query::select();
        select
            .column(GroupRow::Id)
            .from(GroupRow::Table)
            .and_where(Expr::col(GroupRow::Id).is_in(groups.into_iter().map(StoredId::stored)));
        Ok(transaction.fetch_all(&select).await?.len() == wanted)
    }

    async fn group_restricts_documents(
        transaction: &mut Transaction,
        group: GroupId,
    ) -> Result<bool, StoreError> {
        let mut select = Query::select();
        select
            .expr(Expr::val(1))
            .from(RestrictionGroupRow::Table)
            .and_where(Expr::col(RestrictionGroupRow::Group).eq(group.stored()))
            .limit(1);
        Ok(transaction.fetch_optional(&select).await?.is_some())
    }
}

#[cfg(test)]
#[path = "tests/document_restrictions.rs"]
mod tests;
