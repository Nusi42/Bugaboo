//! The trash of a project's documents as a reader sees it (DOC-08, ADR-0051, decision 11): the folders and
//! documents that were deleted on their own, since a moment, that a condition of sight takes. What went into the
//! trash with a folder is not read on its own: it comes back with the folder.

use bb_core::document::{Document, EntryKind, Folder};
use bb_core::id::FolderId;
use jiff::Timestamp;
use sea_query::{Cond, Expr, ExprTrait as _, Order};

use super::{document_select, documents_where, folder_select, folders_where};
use crate::db::{StoredId as _, Transaction, to_micros};
use crate::error::StoreError;
use crate::schema::{Computed, DocumentRow, FolderRow};

/// The newest `limit` folders that were deleted on their own (not with a folder above them), since
/// `since` or later, that `which` takes: the one statement of the trash of a project for a reader.
pub(crate) async fn trashed_folders_where(
    transaction: &mut Transaction,
    which: Cond,
    since: Timestamp,
    limit: u64,
) -> Result<Vec<Folder>, StoreError> {
    let mut select = folder_select();
    select
        .cond_where(which)
        .and_where(Expr::col(FolderRow::DeletedAt).gte(to_micros(since)))
        .and_where(Expr::col(FolderRow::DeletedWith).is_null())
        .order_by(FolderRow::DeletedAt, Order::Desc)
        .order_by(FolderRow::Address, Order::Asc)
        .limit(limit);
    folders_where(transaction, &select).await
}

/// The documents that were deleted on their own, since `since` or later, that `which` takes, as
/// [`trashed_folders_where`] for folders.
pub(crate) async fn trashed_documents_where(
    transaction: &mut Transaction,
    which: Cond,
    since: Timestamp,
    limit: u64,
) -> Result<Vec<Document>, StoreError> {
    let mut select = document_select();
    select
        .cond_where(which)
        .and_where(Expr::col(DocumentRow::DeletedAt).gte(to_micros(since)))
        .and_where(Expr::col(DocumentRow::DeletedWith).is_null())
        .order_by(DocumentRow::DeletedAt, Order::Desc)
        .order_by(DocumentRow::Address, Order::Asc)
        .limit(limit);
    documents_where(transaction, &select).await
}

/// How many documents of each kind went into the trash with each of `folders` (they carry that folder as the one they
/// were deleted with), among those that `which` takes: (the folder, the kind, the count).
pub(crate) async fn trashed_inside(
    transaction: &mut Transaction,
    which: Cond,
    folders: &[FolderId],
) -> Result<Vec<(FolderId, EntryKind, u64)>, StoreError> {
    if folders.is_empty() {
        return Ok(Vec::new());
    }
    let mut select = sea_query::Query::select();
    select
        .columns([DocumentRow::DeletedWith, DocumentRow::Kind])
        .expr_as(Expr::col(DocumentRow::Id).count(), Computed::Total)
        .from(DocumentRow::Table)
        .cond_where(which)
        .and_where(
            Expr::col(DocumentRow::DeletedWith).is_in(
                folders
                    .iter()
                    .map(|folder| folder.stored())
                    .collect::<Vec<_>>(),
            ),
        )
        .group_by_col(DocumentRow::DeletedWith)
        .group_by_col(DocumentRow::Kind)
        .order_by(DocumentRow::DeletedWith, Order::Asc)
        .order_by(DocumentRow::Kind, Order::Asc);
    transaction
        .fetch_all(&select)
        .await?
        .iter()
        .map(|row| {
            let kind = EntryKind::from_code(&row.get::<String>(DocumentRow::Kind)?)
                .ok_or(StoreError::Corrupt("the kind of a document"))?;
            let total: i64 = row.get(Computed::Total)?;
            Ok((
                row.id::<FolderId>(DocumentRow::DeletedWith)?,
                kind,
                u64::try_from(total).map_err(|_| StoreError::Corrupt("a count"))?,
            ))
        })
        .collect()
}
