//! Keeping the rows of folders, documents and stored contents in the index (DOC-05, ADR-0016,
//! amendment 2026-12-04): the name of a folder; the name of a document and the Markdown of the
//! newest version of a page; and the text inside a stored file, once for its content however many
//! documents point to it, while the child's reading of it is kept (it goes when the file is held
//! back, ADR-0052, decision 3). As for issues, the rows of a record are made from what is stored
//! when this runs, so reading an event twice, a reader that stops half way and the rebuild all write
//! the same rows. A folder or a document in the trash, or one that is not there, has no rows
//! afterwards.

use std::collections::BTreeSet;

use bb_app::ports::BoxFuture;

use bb_core::id::{DocumentId, FolderId};
use bb_core::security_log::Digest;
use bb_core::text_index::TextSource;
use bb_core::text_words::prepare_joined;
use sea_query::{Expr, ExprTrait as _, Iden, Order, Query, SimpleExpr};

use super::write::ISSUES_PER_STEP;
use crate::db::{Database, STATEMENT_ITEMS, StoredId as _, Transaction, rows_per_insert};
use crate::error::StoreError;
use crate::locks::LockClass;
use crate::schema::{DocumentRow, DocumentVersionRow, FileTextRow, FolderRow, TextIndexRow};

/// The name the newest version of a document has in a statement that joins it.
#[derive(Clone, Copy, Iden)]
enum Newest {
    /// The versions a sub-select reads to find the newest one.
    #[iden = "newest"]
    Versions,
}

/// The owner of a row of the index among the folders, documents and contents.
#[derive(Clone, Copy)]
enum Owner {
    Folder(FolderId),
    Document(DocumentId),
    Content(Digest),
}

/// One row to write.
struct Row {
    owner: Owner,
    source: TextSource,
    words: String,
}

/// The columns a row of a folder, a document or a content binds when it is written.
const WRITTEN: [TextIndexRow; 6] = [
    TextIndexRow::Folder,
    TextIndexRow::Document,
    TextIndexRow::Content,
    TextIndexRow::Source,
    TextIndexRow::SourceRef,
    TextIndexRow::Words,
];

/// The condition that joins the newest version of a document (the table `document`) as
/// `document_version`: the version with the highest number of the document. The one place that
/// says which version of a document search reads.
pub(crate) fn newest_version_of_document() -> SimpleExpr {
    let mut newest = Query::select();
    newest
        .expr(Expr::col((Newest::Versions, DocumentVersionRow::RecordVersion)).max())
        .from_as(DocumentVersionRow::Table, Newest::Versions)
        .and_where(
            Expr::col((Newest::Versions, DocumentVersionRow::Document))
                .equals((DocumentRow::Table, DocumentRow::Id)),
        );
    Expr::col((DocumentVersionRow::Table, DocumentVersionRow::Document))
        .equals((DocumentRow::Table, DocumentRow::Id))
        .and(
            Expr::col((DocumentVersionRow::Table, DocumentVersionRow::RecordVersion))
                .in_subquery(newest),
        )
}

/// Makes the rows of these documents what their stored texts say now: the name, and the Markdown
/// of the newest version of a page. The text inside a file is a row of its content.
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
        let mut select = Query::select();
        select
            .columns([
                (DocumentRow::Table, DocumentRow::Id),
                (DocumentRow::Table, DocumentRow::Name),
            ])
            .column((DocumentVersionRow::Table, DocumentVersionRow::Text))
            .from(DocumentRow::Table)
            .left_join(DocumentVersionRow::Table, newest_version_of_document())
            .and_where(Expr::col((DocumentRow::Table, DocumentRow::Id)).is_in(bound.clone()))
            .and_where(Expr::col((DocumentRow::Table, DocumentRow::DeletedAt)).is_null());
        let mut rows = Vec::new();
        for row in transaction.fetch_all(&select).await? {
            let owner = Owner::Document(row.id::<DocumentId>(DocumentRow::Id)?);
            let name: String = row.get(DocumentRow::Name)?;
            push(&mut rows, owner, TextSource::Name, Some(&name));
            let page = row.get::<Option<String>>(DocumentVersionRow::Text)?;
            push(&mut rows, owner, TextSource::Page, page.as_deref());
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

/// Makes the rows of these stored contents what the text read from them says now: one row for the
/// text inside each, none for a content whose text was not read, gave none, or went.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn reindex_contents(
    transaction: &mut Transaction,
    contents: &[Digest],
) -> Result<(), StoreError> {
    if contents.is_empty() {
        return Ok(());
    }
    transaction.advisory_lock(LockClass::TextIndex, 0).await?;
    for chunk in contents.chunks(ISSUES_PER_STEP) {
        let bound: Vec<Vec<u8>> = chunk.iter().map(|hash| hash.as_bytes().to_vec()).collect();
        let mut select = Query::select();
        select
            .columns([FileTextRow::Hash, FileTextRow::Text])
            .from(FileTextRow::Table)
            .and_where(Expr::col(FileTextRow::Hash).is_in(bound.clone()));
        let mut rows = Vec::new();
        for row in transaction.fetch_all(&select).await? {
            let hash = Digest::from_slice(&row.get::<Vec<u8>>(FileTextRow::Hash)?)
                .ok_or(StoreError::Corrupt("a file hash"))?;
            let text = row.get::<Option<String>>(FileTextRow::Text)?;
            push(
                &mut rows,
                Owner::Content(hash),
                TextSource::FileText,
                text.as_deref(),
            );
        }
        let mut delete = Query::delete();
        delete
            .from_table(TextIndexRow::Table)
            .and_where(Expr::col(TextIndexRow::Content).is_in(bound));
        transaction.execute(&delete).await?;
        insert_rows(transaction, &rows).await?;
    }
    Ok(())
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

/// Makes the rows of every folder, document and stored content what the stored texts say now, a page and a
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
    let contents = rebuild_table(
        database,
        (FileTextRow::Table, FileTextRow::Hash),
        |tx, hashes| {
            Box::pin(async move {
                let hashes = hashes
                    .iter()
                    .map(|bytes| {
                        Digest::from_slice(bytes).ok_or(StoreError::Corrupt("a file hash"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                reindex_contents(tx, &hashes).await
            })
        },
    )
    .await?;
    Ok(folders.saturating_add(documents).saturating_add(contents))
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
    for chunk in rows.chunks(rows_per_insert(WRITTEN.len())) {
        let mut insert = Query::insert();
        insert.into_table(TextIndexRow::Table).columns(WRITTEN);
        for row in chunk {
            let (folder, document, content, source_ref) = match row.owner {
                Owner::Folder(id) => (Some(id.stored()), None, None, id.stored()),
                Owner::Document(id) => (None, Some(id.stored()), None, id.stored()),
                // A content has no record of its own: the first half of its hash stands for it.
                Owner::Content(hash) => {
                    let bytes = hash.as_bytes().to_vec();
                    let half = bytes.get(..16).map(<[u8]>::to_vec).unwrap_or_default();
                    (None, None, Some(bytes), half)
                }
            };
            insert
                .values([
                    Expr::val(folder),
                    Expr::val(document),
                    Expr::val(content),
                    Expr::val(row.source.code()),
                    Expr::val(source_ref),
                    Expr::val(row.words.as_str()),
                ])
                .map_err(|_| StoreError::Corrupt("a row of the text index"))?;
        }
        transaction.execute(&insert).await?;
    }
    Ok(())
}
