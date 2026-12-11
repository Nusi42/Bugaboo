//! The trash of a project's documents as a reader sees it (DOC-08, ADR-0051, decision 11): the folders and
//! documents that were deleted on their own, since a moment, that a condition of sight takes. What went into the
//! trash with a folder is not read on its own: it comes back with the folder.

use bb_core::document::{Document, Folder};
use jiff::Timestamp;
use sea_query::{Cond, Expr, ExprTrait as _, Order};

use super::{document_select, documents_where, folder_select, folders_where};
use crate::db::{Transaction, to_micros};
use crate::error::StoreError;
use crate::schema::{DocumentRow, FolderRow};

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
