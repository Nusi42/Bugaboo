//! The locks for editing of files (DOC-07, ADR-0051, decision 10): at most one row for each file,
//! its document the key, so two people locking at once give one row and one refusal.

use bb_core::document::FileLock;
use bb_core::id::{DocumentId, FolderId, UserId};
use jiff::Timestamp;
use sea_query::{Expr, ExprTrait as _, OnConflict, Order, Query, SelectStatement};

use crate::db::{Reader, Row, StoredId as _, Transaction, to_micros};
use crate::error::StoreError;
use crate::schema::{Computed, DocumentRow, FileLockRow};

const COLUMNS: [FileLockRow; 3] = [
    FileLockRow::Document,
    FileLockRow::Holder,
    FileLockRow::Since,
];

pub(super) fn select() -> SelectStatement {
    let mut select = Query::select();
    select.columns(COLUMNS).from(FileLockRow::Table);
    select
}

pub(super) fn read(row: &Row) -> Result<FileLock, StoreError> {
    Ok(FileLock {
        document: row.id(FileLockRow::Document)?,
        holder: row.id(FileLockRow::Holder)?,
        since: row.time(FileLockRow::Since)?,
    })
}

pub(super) async fn of_file(
    transaction: &mut Transaction,
    document: DocumentId,
) -> Result<Option<FileLock>, StoreError> {
    let mut select = select();
    select.and_where(Expr::col(FileLockRow::Document).eq(document.stored()));
    transaction
        .fetch_optional(&select)
        .await?
        .as_ref()
        .map(read)
        .transpose()
}

pub(super) async fn of_files(
    transaction: &mut Transaction,
    documents: Vec<DocumentId>,
) -> Result<Vec<FileLock>, StoreError> {
    let documents: Vec<Vec<u8>> = documents.iter().map(|document| document.stored()).collect();
    let mut select = select();
    select.and_where(Expr::col(FileLockRow::Document).is_in(documents));
    transaction
        .fetch_all(&select)
        .await?
        .iter()
        .map(read)
        .collect()
}

pub(super) async fn insert(
    transaction: &mut Transaction,
    lock: &FileLock,
) -> Result<bool, StoreError> {
    let mut insert = Query::insert();
    insert
        .into_table(FileLockRow::Table)
        .columns(COLUMNS)
        .values([
            Expr::val(lock.document.stored()),
            Expr::val(lock.holder.stored()),
            Expr::val(to_micros(lock.since)),
        ])
        .map_err(|_| StoreError::Corrupt("a lock of a file"))?
        .on_conflict(
            OnConflict::column(FileLockRow::Document)
                .do_nothing()
                .to_owned(),
        );
    Ok(transaction.execute(&insert).await? > 0)
}

pub(super) async fn delete(
    transaction: &mut Transaction,
    document: DocumentId,
) -> Result<bool, StoreError> {
    let mut delete = Query::delete();
    delete
        .from_table(FileLockRow::Table)
        .and_where(Expr::col(FileLockRow::Document).eq(document.stored()));
    Ok(transaction.execute(&delete).await? > 0)
}

pub(super) async fn over(
    reader: &mut impl Reader,
    now: Timestamp,
    limit: u64,
) -> Result<Vec<FileLock>, StoreError> {
    let mut select = select();
    select
        .and_where(Expr::col(FileLockRow::Since).lte(to_micros(FileLock::over_when_taken_by(now))))
        .order_by(FileLockRow::Since, Order::Asc)
        .limit(limit);
    reader.fetch_all(&select).await?.iter().map(read).collect()
}

pub(super) async fn end_of(
    transaction: &mut Transaction,
    person: UserId,
) -> Result<Vec<FileLock>, StoreError> {
    let mut select = select();
    select.and_where(Expr::col(FileLockRow::Holder).eq(person.stored()));
    let locks = transaction
        .fetch_all(&select)
        .await?
        .iter()
        .map(read)
        .collect::<Result<Vec<_>, _>>()?;
    let mut delete = Query::delete();
    delete
        .from_table(FileLockRow::Table)
        .and_where(Expr::col(FileLockRow::Holder).eq(person.stored()));
    transaction.execute(&delete).await?;
    Ok(locks)
}

pub(super) async fn by_others_in(
    transaction: &mut Transaction,
    folders: Vec<FolderId>,
    person: UserId,
) -> Result<u64, StoreError> {
    let folders: Vec<Vec<u8>> = folders.iter().map(|folder| folder.stored()).collect();
    let mut select = Query::select();
    select
        .expr_as(
            Expr::col((FileLockRow::Table, FileLockRow::Document)).count(),
            Computed::Total,
        )
        .from(FileLockRow::Table)
        .inner_join(
            DocumentRow::Table,
            Expr::col((DocumentRow::Table, DocumentRow::Id))
                .equals((FileLockRow::Table, FileLockRow::Document)),
        )
        .and_where(Expr::col((DocumentRow::Table, DocumentRow::Folder)).is_in(folders))
        .and_where(Expr::col((FileLockRow::Table, FileLockRow::Holder)).ne(person.stored()));
    match transaction.fetch_optional(&select).await? {
        Some(row) => u64::try_from(row.get::<i64>(Computed::Total)?)
            .map_err(|_| StoreError::Corrupt("a count")),
        None => Ok(0),
    }
}
