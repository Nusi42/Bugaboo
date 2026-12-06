//! Keeping the rows of folders and documents in the index (DOC-05, ADR-0016, amendment
//! 2026-12-04): the name of a folder; the name of a document, the Markdown of the newest version of
//! a page, and the text inside the file of the newest version of a file, when the child read one and
//! the file may be given (ADR-0052, decision 3). As for issues, the rows of a record are made from
//! what is stored when this runs, so reading an event twice, a reader that stops half way and the
//! rebuild all write the same rows. A folder or a document in the trash, or one that is not there,
//! has no rows afterwards.

use std::collections::BTreeSet;

use bb_app::ports::BoxFuture;

use bb_core::file_check::CheckState;
use bb_core::id::{DocumentId, EntityId, FolderId};
use bb_core::security_log::Digest;
use bb_core::text_index::TextSource;
use bb_core::text_words::prepare_joined;
use sea_query::{Alias, Expr, ExprTrait as _, Iden, Order, Query};

use super::write::ISSUES_PER_STEP;
use crate::db::{Database, STATEMENT_ITEMS, StoredId as _, Transaction, rows_per_insert};
use crate::error::StoreError;
use crate::locks::LockClass;
use crate::schema::{
    DocumentRow, DocumentVersionRow, FileCheckRow, FileTextRow, FolderRow, TextIndexRow,
};

/// The names of what the read of the texts of documents answers.
#[derive(Clone, Copy, Iden)]
enum Read {
    Id,
    Name,
    Page,
    FileText,
    Checked,
    /// The newest version of each document, as the statement names it.
    Newest,
}

/// The owner of a row of the index among the folders and documents.
#[derive(Clone, Copy)]
enum Owner {
    Folder(FolderId),
    Document(DocumentId),
}

/// One row to write.
struct Row {
    owner: Owner,
    source: TextSource,
    words: String,
}

/// How many columns a row of a folder or document binds when it is written.
const WRITTEN_COLUMNS: usize = 4;

/// Makes the rows of these documents what their stored texts say now.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn reindex_documents(
    transaction: &mut Transaction,
    documents: &[DocumentId],
) -> Result<(), StoreError> {
    if documents.is_empty() {
        return Ok(());
    }
    transaction.advisory_lock(LockClass::TextIndex, 0).await?;
    for chunk in documents.chunks(ISSUES_PER_STEP) {
        let bound: Vec<Vec<u8>> = chunk.iter().map(|id| id.stored()).collect();
        let mut rows = Vec::new();
        for row in transaction
            .fetch_all(&documents_select(bound.clone()))
            .await?
        {
            let document = row.id::<DocumentId>(Read::Id)?;
            let given = row
                .get::<Option<String>>(Read::Checked)?
                .map_or(Some(CheckState::Unchecked), |code| {
                    CheckState::from_code(&code)
                })
                .is_some_and(CheckState::is_given);
            let texts = [
                (TextSource::Name, Some(row.get::<String>(Read::Name)?)),
                (TextSource::Page, row.get::<Option<String>>(Read::Page)?),
                (
                    TextSource::FileText,
                    row.get::<Option<String>>(Read::FileText)?.filter(|_| given),
                ),
            ];
            for (source, text) in texts {
                push(
                    &mut rows,
                    Owner::Document(document),
                    source,
                    text.as_deref(),
                );
            }
        }
        let mut delete = Query::delete();
        delete
            .from_table(TextIndexRow::Table)
            .and_where(Expr::col(TextIndexRow::Document).is_in(bound));
        transaction.execute(&delete).await?;
        insert_rows(transaction, &rows).await?;
    }
    Ok(())
}

/// The statement that reads the name of each document outside the trash, the Markdown or the file
/// text of its newest version, and the state of the check of that file.
fn documents_select(bound: Vec<Vec<u8>>) -> sea_query::SelectStatement {
    let newest = Alias::new(Read::Newest.to_string());
    let mut newest_version = Query::select();
    newest_version
        .expr(Expr::col((newest.clone(), DocumentVersionRow::RecordVersion)).max())
        .from_as(DocumentVersionRow::Table, newest.clone())
        .and_where(
            Expr::col((newest, DocumentVersionRow::Document))
                .equals((DocumentRow::Table, DocumentRow::Id)),
        );
    let mut select = Query::select();
    select
        .expr_as(Expr::col((DocumentRow::Table, DocumentRow::Id)), Read::Id)
        .expr_as(
            Expr::col((DocumentRow::Table, DocumentRow::Name)),
            Read::Name,
        )
        .expr_as(
            Expr::col((DocumentVersionRow::Table, DocumentVersionRow::Text)),
            Read::Page,
        )
        .expr_as(
            Expr::col((FileTextRow::Table, FileTextRow::Text)),
            Read::FileText,
        )
        .expr_as(
            Expr::col((FileCheckRow::Table, FileCheckRow::State)),
            Read::Checked,
        )
        .from(DocumentRow::Table)
        .left_join(
            DocumentVersionRow::Table,
            Expr::col((DocumentVersionRow::Table, DocumentVersionRow::Document))
                .equals((DocumentRow::Table, DocumentRow::Id))
                .and(
                    Expr::col((DocumentVersionRow::Table, DocumentVersionRow::RecordVersion))
                        .in_subquery(newest_version),
                ),
        )
        .left_join(
            FileTextRow::Table,
            Expr::col((FileTextRow::Table, FileTextRow::Hash))
                .equals((DocumentVersionRow::Table, DocumentVersionRow::File)),
        )
        .left_join(
            FileCheckRow::Table,
            Expr::col((FileCheckRow::Table, FileCheckRow::Hash))
                .equals((DocumentVersionRow::Table, DocumentVersionRow::File)),
        )
        .and_where(Expr::col((DocumentRow::Table, DocumentRow::Id)).is_in(bound))
        .and_where(Expr::col((DocumentRow::Table, DocumentRow::DeletedAt)).is_null());
    select
}

/// Makes the rows of these folders what their names say now.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn reindex_folders(
    transaction: &mut Transaction,
    folders: &[FolderId],
) -> Result<(), StoreError> {
    if folders.is_empty() {
        return Ok(());
    }
    transaction.advisory_lock(LockClass::TextIndex, 0).await?;
    for chunk in folders.chunks(ISSUES_PER_STEP) {
        let bound: Vec<Vec<u8>> = chunk.iter().map(|id| id.stored()).collect();
        let mut select = Query::select();
        select
            .columns([FolderRow::Id, FolderRow::Name])
            .from(FolderRow::Table)
            .and_where(Expr::col(FolderRow::Id).is_in(bound.clone()))
            .and_where(Expr::col(FolderRow::DeletedAt).is_null());
        let mut rows = Vec::new();
        for row in transaction.fetch_all(&select).await? {
            let name: String = row.get(FolderRow::Name)?;
            push(
                &mut rows,
                Owner::Folder(row.id(FolderRow::Id)?),
                TextSource::Name,
                Some(&name),
            );
        }
        let mut delete = Query::delete();
        delete
            .from_table(TextIndexRow::Table)
            .and_where(Expr::col(TextIndexRow::Folder).is_in(bound));
        transaction.execute(&delete).await?;
        insert_rows(transaction, &rows).await?;
    }
    Ok(())
}

/// Makes the rows of these folders and of everything inside them, at any depth and also in the
/// trash: a folder that goes into the trash or comes back takes what it holds along (ADR-0051,
/// decision 11), and its event names only the folder.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn reindex_folder_trees(
    transaction: &mut Transaction,
    roots: &[FolderId],
) -> Result<(), StoreError> {
    let mut folders: BTreeSet<[u8; 16]> = roots.iter().map(|root| root.to_stored()).collect();
    let mut level: Vec<Vec<u8>> = folders.iter().map(|folder| folder.to_vec()).collect();
    // One statement for each level of the tree below the roots, not for each folder.
    while !level.is_empty() {
        let mut next = Vec::new();
        for chunk in level.chunks(STATEMENT_ITEMS) {
            let mut select = Query::select();
            select
                .column(FolderRow::Id)
                .from(FolderRow::Table)
                .and_where(Expr::col(FolderRow::Parent).is_in(chunk.to_vec()));
            for row in transaction.fetch_all(&select).await? {
                let id = row.id::<FolderId>(FolderRow::Id)?.to_stored();
                if folders.insert(id) {
                    next.push(id.to_vec());
                }
            }
        }
        level = next;
    }
    let all: Vec<Vec<u8>> = folders.iter().map(|folder| folder.to_vec()).collect();
    let mut documents = Vec::new();
    for chunk in all.chunks(STATEMENT_ITEMS) {
        let mut select = Query::select();
        select
            .column(DocumentRow::Id)
            .from(DocumentRow::Table)
            .and_where(Expr::col(DocumentRow::Folder).is_in(chunk.to_vec()));
        for row in transaction.fetch_all(&select).await? {
            documents.push(row.id::<DocumentId>(DocumentRow::Id)?);
        }
    }
    let folders = folders
        .into_iter()
        .map(|bytes| FolderId::read(bytes.to_vec()))
        .collect::<Result<Vec<_>, _>>()?;
    reindex_folders(transaction, &folders).await?;
    reindex_documents(transaction, &documents).await
}

/// The documents with a version that points to the stored content: whose rows may change once its
/// text is read.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn documents_with_file(
    transaction: &mut Transaction,
    hash: Digest,
) -> Result<Vec<DocumentId>, StoreError> {
    let mut select = Query::select();
    select
        .distinct()
        .column(DocumentVersionRow::Document)
        .from(DocumentVersionRow::Table)
        .and_where(Expr::col(DocumentVersionRow::File).eq(hash.as_bytes().to_vec()));
    transaction
        .fetch_all(&select)
        .await?
        .iter()
        .map(|row| row.id::<DocumentId>(DocumentVersionRow::Document))
        .collect()
}

/// Makes the rows of every folder and document what the stored texts say now, a page and a
/// transaction at a time. Returns how many it read.
pub(super) async fn rebuild_documents(database: &Database) -> Result<u64, StoreError> {
    let folders = rebuild_table(database, (FolderRow::Table, FolderRow::Id), |tx, ids| {
        Box::pin(async move {
            let ids = ids
                .into_iter()
                .map(FolderId::read)
                .collect::<Result<Vec<_>, _>>()?;
            reindex_folders(tx, &ids).await
        })
    })
    .await?;
    let documents = rebuild_table(
        database,
        (DocumentRow::Table, DocumentRow::Id),
        |tx, ids| {
            Box::pin(async move {
                let ids = ids
                    .into_iter()
                    .map(DocumentId::read)
                    .collect::<Result<Vec<_>, _>>()?;
                reindex_documents(tx, &ids).await
            })
        },
    )
    .await?;
    Ok(folders.saturating_add(documents))
}

/// What one page of the rebuild does with the IDs it read.
type PageStep =
    for<'t> fn(&'t mut Transaction, Vec<Vec<u8>>) -> BoxFuture<'t, Result<(), StoreError>>;

/// The one loop of the rebuild over one table (issues, folders, documents), a page of IDs and a
/// transaction at a time in their order.
pub(super) async fn rebuild_table<T: Iden + Copy + 'static>(
    database: &Database,
    (table, id): (T, T),
    step: PageStep,
) -> Result<u64, StoreError> {
    let mut after: Option<Vec<u8>> = None;
    let mut read = 0_u64;
    loop {
        let mut transaction = database.begin().await?;
        let mut select = Query::select();
        select
            .column(id)
            .from(table)
            .order_by(id, Order::Asc)
            .limit(u64::try_from(ISSUES_PER_STEP).unwrap_or(u64::MAX));
        if let Some(after) = &after {
            select.and_where(Expr::col(id).gt(after.clone()));
        }
        let ids: Vec<Vec<u8>> = transaction
            .fetch_all(&select)
            .await?
            .iter()
            .map(|row| row.get(id))
            .collect::<Result<_, _>>()?;
        let last = ids.last().cloned();
        let count = ids.len();
        step(&mut transaction, ids).await?;
        transaction.commit().await?;
        read = read.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
        match last {
            Some(last) if count == ISSUES_PER_STEP => after = Some(last),
            _ => return Ok(read),
        }
    }
}

/// Adds the row of a text when it has words.
fn push(rows: &mut Vec<Row>, owner: Owner, source: TextSource, text: Option<&str>) {
    let Some(text) = text else {
        return;
    };
    let words = prepare_joined(text);
    if !words.is_empty() {
        rows.push(Row {
            owner,
            source,
            words,
        });
    }
}

/// Adds rows, as many to a statement as one may bind.
async fn insert_rows(transaction: &mut Transaction, rows: &[Row]) -> Result<(), StoreError> {
    for chunk in rows.chunks(rows_per_insert(WRITTEN_COLUMNS)) {
        let mut insert = Query::insert();
        insert.into_table(TextIndexRow::Table).columns([
            TextIndexRow::Folder,
            TextIndexRow::Document,
            TextIndexRow::Source,
            TextIndexRow::SourceRef,
            TextIndexRow::Words,
        ]);
        for row in chunk {
            let (folder, document, own) = match row.owner {
                Owner::Folder(id) => (Some(id.stored()), None, EntityId::from(id)),
                Owner::Document(id) => (None, Some(id.stored()), EntityId::from(id)),
            };
            insert
                .values([
                    Expr::val(folder),
                    Expr::val(document),
                    Expr::val(row.source.code()),
                    Expr::val(own.stored()),
                    Expr::val(row.words.as_str()),
                ])
                .map_err(|_| StoreError::Corrupt("a row of the text index"))?;
        }
        transaction.execute(&insert).await?;
    }
    Ok(())
}
