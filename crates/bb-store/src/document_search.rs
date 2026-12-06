//! The statements of *Search documents* (DOC-05, ADR-0016, amendment 2026-12-04): the folders and
//! the documents that have every word, each kind in one statement with the words, the one condition
//! of sight of documents and the order of the search in it; and one statement for the texts of the
//! hits that hold the first word, which the piece of a hit is cut from. A page of five hits and one
//! of forty cost the same three statements (PERF-N1).
//!
//! The order is by three keys, the greatest first: whether the name holds the words (an expression,
//! `CASE WHEN …`, or always for a search of names), when it changed last, and its ID. A page goes on
//! after the keys of the last hit of the page before.

use bb_core::document::{DocumentAddress, EntryKind};
use bb_core::document_search::{DocumentHits, DocumentSearch, FoundEntry, FoundText, HitCursor};
use bb_core::id::{EntityId, FolderId, ProjectId};
use bb_core::security_log::Digest;
use bb_core::text_index::{FileText, TextSource};
use bb_core::text_words::{SearchWord, search_words};
use sea_query::{
    Cond, Expr, ExprTrait as _, Iden, OnConflict, Order, Query, SelectStatement, SimpleExpr,
};

use crate::db::{Database, Dialect, StoredId as _, to_micros};
use crate::error::StoreError;
use crate::schema::{DocumentRow, FileTextRow, FolderRow, TextIndexRow};
use crate::sight::{Entries, document_sight_condition};
use crate::text_index::{
    TextOwner, TextScope, TextSearch, documents_with_file, reindex_documents, row_has_word,
    text_owners,
};

/// The names of what a statement of hits answers.
#[derive(Clone, Copy, Iden)]
enum Hit {
    Id,
    Address,
    Name,
    Kind,
    Project,
    Parent,
    ChangedAt,
    InName,
}

/// The columns of one table of entries, as the statement of its hits reads them.
struct Columns {
    entries: Entries,
    owner: TextOwner,
    table: DocumentTable,
}

/// The table of folders or documents and its columns.
#[derive(Clone, Copy)]
enum DocumentTable {
    Folders,
    Documents,
}

impl DocumentTable {
    fn id(self) -> SimpleExpr {
        match self {
            Self::Folders => Expr::col((FolderRow::Table, FolderRow::Id)),
            Self::Documents => Expr::col((DocumentRow::Table, DocumentRow::Id)),
        }
    }

    fn changed_at(self) -> SimpleExpr {
        match self {
            Self::Folders => Expr::col((FolderRow::Table, FolderRow::ChangedAt)),
            Self::Documents => Expr::col((DocumentRow::Table, DocumentRow::ChangedAt)),
        }
    }
}

const FOLDERS: Columns = Columns {
    entries: Entries::Folders,
    owner: TextOwner::Folder,
    table: DocumentTable::Folders,
};

const DOCUMENTS: Columns = Columns {
    entries: Entries::Documents,
    owner: TextOwner::Document,
    table: DocumentTable::Documents,
};

/// The folders and documents that have every word, at most `limit` of each kind after the cursor,
/// and their texts that hold the first word.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn search_documents(
    database: &Database,
    search: &DocumentSearch,
) -> Result<DocumentHits, StoreError> {
    let words = search_words(&search.text);
    let Some(first) = words.first() else {
        return Ok(DocumentHits::default());
    };
    let dialect = database.dialect();
    let mut entries = Vec::new();
    for columns in [FOLDERS, DOCUMENTS] {
        let select = hits_select(dialect, search, &words, &columns);
        for row in database.fetch_all(&select).await? {
            entries.push(FoundEntry {
                kind: match columns.table {
                    DocumentTable::Folders => EntryKind::Folder,
                    DocumentTable::Documents => {
                        EntryKind::from_code(&row.get::<String>(Hit::Kind)?)
                            .ok_or(StoreError::Corrupt("the kind of a document"))?
                    }
                },
                id: row.id::<EntityId>(Hit::Id)?,
                address: DocumentAddress::try_from(row.get::<String>(Hit::Address)?)
                    .map_err(|_| StoreError::Corrupt("the address of a document"))?,
                name: row.get(Hit::Name)?,
                project: row.id::<ProjectId>(Hit::Project)?,
                parent: row.optional_id::<FolderId>(Hit::Parent)?,
                changed_at: row.time(Hit::ChangedAt)?,
                in_name: row.get::<i64>(Hit::InName)? == 1,
            });
        }
    }
    let texts = texts_of(database, dialect, &entries, first).await?;
    Ok(DocumentHits {
        first: Some(first.clone()),
        entries,
        texts,
    })
}

/// The statement of the hits of one table.
fn hits_select(
    dialect: Dialect,
    search: &DocumentSearch,
    prepared: &[SearchWord],
    columns: &Columns,
) -> SelectStatement {
    let words = |scope| TextSearch {
        words: prepared,
        scope,
    };
    let id = columns.table.id();
    let scope = if search.only_names {
        TextScope::Source(TextSource::Name)
    } else {
        TextScope::Documents
    };
    // Whether the name holds every word: always, when only names are searched.
    let name_hit = (!search.only_names).then(|| {
        Cond::all().add(id.clone().in_subquery(text_owners(
            dialect,
            &words(TextScope::Source(TextSource::Name)),
            columns.owner,
        )))
    });
    let in_name: SimpleExpr = match &name_hit {
        Some(hit) => Expr::case(hit.clone(), 1_i64).finally(0_i64).into(),
        None => Expr::val(1_i64),
    };
    let mut select = Query::select();
    match columns.table {
        DocumentTable::Folders => {
            select
                .expr_as(
                    Expr::col((FolderRow::Table, FolderRow::Address)),
                    Hit::Address,
                )
                .expr_as(Expr::col((FolderRow::Table, FolderRow::Name)), Hit::Name)
                .expr_as(
                    Expr::col((FolderRow::Table, FolderRow::Project)),
                    Hit::Project,
                )
                .expr_as(
                    Expr::col((FolderRow::Table, FolderRow::Parent)),
                    Hit::Parent,
                )
                .from(FolderRow::Table);
        }
        DocumentTable::Documents => {
            select
                .expr_as(
                    Expr::col((DocumentRow::Table, DocumentRow::Address)),
                    Hit::Address,
                )
                .expr_as(
                    Expr::col((DocumentRow::Table, DocumentRow::Name)),
                    Hit::Name,
                )
                .expr_as(
                    Expr::col((DocumentRow::Table, DocumentRow::Kind)),
                    Hit::Kind,
                )
                .expr_as(
                    Expr::col((DocumentRow::Table, DocumentRow::Project)),
                    Hit::Project,
                )
                .expr_as(
                    Expr::col((DocumentRow::Table, DocumentRow::Folder)),
                    Hit::Parent,
                )
                .from(DocumentRow::Table);
        }
    }
    select
        .expr_as(id.clone(), Hit::Id)
        .expr_as(columns.table.changed_at(), Hit::ChangedAt)
        .expr_as(in_name.clone(), Hit::InName)
        .cond_where(document_sight_condition(&search.sight, columns.entries))
        .and_where(
            id.clone()
                .in_subquery(text_owners(dialect, &words(scope), columns.owner)),
        );
    if let Some(after) = &search.after {
        select.cond_where(after_cursor(after, name_hit, columns.table));
    }
    select
        .order_by_expr(in_name, Order::Desc)
        .order_by_expr(columns.table.changed_at(), Order::Desc)
        .order_by_expr(id, Order::Desc)
        .limit(search.limit);
    select
}

/// The hits that come after the last hit of a page, by the order of the search.
fn after_cursor(after: &HitCursor, name_hit: Option<Cond>, table: DocumentTable) -> Cond {
    let at = to_micros(after.changed_at);
    let later = Cond::any().add(table.changed_at().lt(at)).add(
        table
            .changed_at()
            .eq(at)
            .and(table.id().lt(after.id.stored())),
    );
    match (name_hit, after.in_name) {
        // A search of names: every hit holds the words in its name.
        (None, _) => later,
        // After a hit whose name holds the words: the others of that group, then every hit whose
        // name does not.
        (Some(hit), true) => Cond::any()
            .add(hit.clone().not())
            .add(Cond::all().add(hit).add(later)),
        // After a hit whose name does not: only the later ones of that group.
        (Some(hit), false) => Cond::all().add(hit.not()).add(later),
    }
}

/// The texts of the hits that hold the first word, one statement for all of them.
async fn texts_of(
    database: &Database,
    dialect: Dialect,
    entries: &[FoundEntry],
    first: &SearchWord,
) -> Result<Vec<FoundText>, StoreError> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let ids = |kind: fn(EntryKind) -> bool| -> Vec<Vec<u8>> {
        entries
            .iter()
            .filter(|entry| kind(entry.kind))
            .map(|entry| entry.id.stored())
            .collect()
    };
    let owners = Cond::any()
        .add(Expr::col(TextIndexRow::Folder).is_in(ids(|kind| !kind.is_document())))
        .add(Expr::col(TextIndexRow::Document).is_in(ids(EntryKind::is_document)));
    let mut select = Query::select();
    select
        .columns([
            TextIndexRow::Folder,
            TextIndexRow::Document,
            TextIndexRow::Source,
            TextIndexRow::Words,
        ])
        .from(TextIndexRow::Table)
        .cond_where(owners)
        .and_where(row_has_word(dialect, first, TextScope::Documents));
    let mut texts = Vec::new();
    for row in database.fetch_all(&select).await? {
        let owner = match row.optional_id::<EntityId>(TextIndexRow::Document)? {
            Some(document) => document,
            None => row.id::<EntityId>(TextIndexRow::Folder)?,
        };
        texts.push(FoundText {
            owner,
            source: TextSource::from_code(&row.get::<String>(TextIndexRow::Source)?)
                .ok_or(StoreError::Corrupt("the source of a text"))?,
            words: row.get(TextIndexRow::Words)?,
        });
    }
    Ok(texts)
}

/// The text read from a stored content, if it was read.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn file_text(
    database: &Database,
    hash: Digest,
) -> Result<Option<FileText>, StoreError> {
    let mut select = Query::select();
    select
        .columns([FileTextRow::Hash, FileTextRow::Text, FileTextRow::ReadAt])
        .from(FileTextRow::Table)
        .and_where(Expr::col(FileTextRow::Hash).eq(hash.as_bytes().to_vec()));
    database
        .fetch_optional(&select)
        .await?
        .map(|row| {
            Ok(FileText {
                hash: Digest::from_slice(&row.get::<Vec<u8>>(FileTextRow::Hash)?)
                    .ok_or(StoreError::Corrupt("a file hash"))?,
                text: row.get(FileTextRow::Text)?,
                read_at: row.time(FileTextRow::ReadAt)?,
            })
        })
        .transpose()
}

/// Keeps the text read from a stored content, unless one is kept already, and makes the rows of the
/// documents that point to the content again, in one change.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn store_file_text(
    database: &Database,
    text: &FileText,
) -> Result<(), StoreError> {
    let mut transaction = database.begin().await?;
    let mut insert = Query::insert();
    insert
        .into_table(FileTextRow::Table)
        .columns([FileTextRow::Hash, FileTextRow::Text, FileTextRow::ReadAt])
        .values([
            Expr::val(text.hash.as_bytes().to_vec()),
            Expr::val(text.text.clone()),
            Expr::val(to_micros(text.read_at)),
        ])
        .map_err(|_| StoreError::Corrupt("the text of a file"))?
        .on_conflict(
            OnConflict::column(FileTextRow::Hash)
                .do_nothing()
                .to_owned(),
        );
    transaction.execute(&insert).await?;
    let documents = documents_with_file(&mut transaction, text.hash).await?;
    reindex_documents(&mut transaction, &documents).await?;
    transaction.commit().await
}
