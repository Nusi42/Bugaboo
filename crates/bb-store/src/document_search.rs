//! The statements of *Search documents* (DOC-05, ADR-0016, amendment 2026-12-04): the folders and
//! the documents that have every word, each kind in one statement with the words, the one condition
//! of sight of documents and the order of the search in it; then, for the hits a page keeps, one
//! statement that reads the part of each of their texts around the first word, which the piece of a
//! hit is cut from. A page of five hits and one of forty cost the same three statements (PERF-N1),
//! each held to the time of a search (SEC-17), and no whole text, which can be 1 MiB, is read.
//!
//! A document has a word when its name or its newest page has it, or the text inside the stored
//! content of its newest version: that text is one row of its content, however many documents point
//! to it.
//!
//! The order is by three keys, the greatest first: whether the name holds the words (an expression,
//! `CASE WHEN …`, or always for a search of names), when it changed last, and its ID. A page goes on
//! after the keys of the last hit of the page before.

use bb_app::search::SearchFailure;
use bb_core::document::{DocumentAddress, EntryKind};
use bb_core::document_restriction::DocumentSight;
use bb_core::document_search::{
    DocumentSearch, FoundEntry, FoundText, HitCursor, HitPiece, PIECE_WINDOW_BEFORE_CHARS,
    PIECE_WINDOW_CHARS, TextOwnerId, found_in,
};
use bb_core::file_check::CheckState;
use bb_core::id::{EntityId, FolderId, ProjectId};
use bb_core::security_log::Digest;
use bb_core::text_index::{FileText, TextSource};
use bb_core::text_words::{SearchWord, search_words};
use sea_query::{
    Alias, BinOper, Cond, Expr, ExprTrait as _, Func, Iden, OnConflict, Order, Query,
    SelectStatement, SimpleExpr,
};

use crate::db::{Database, Dialect, Row, StoredId as _, to_micros};
use crate::document_sight::{document_sight_condition, folder_sight_condition};
use crate::error::StoreError;
use crate::locks::LockClass;
use crate::schema::{
    DocumentRow, DocumentVersionRow, FileCheckRow, FileTextRow, FolderRow, TextIndexRow,
};
use crate::search::{failed, stopped, time_left};
use crate::text_index::{
    TextOwner, TextScope, newest_version_of_document, reindex_contents, row_has_word, words_in_any,
};

/// The names of what the statements answer.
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
    Content,
    Start,
    Part,
    Length,
}

/// The table of folders or of documents.
#[derive(Clone, Copy)]
enum Table {
    Folders,
    Documents,
}

impl Table {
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

    /// The records of the table the reader sees (the one condition of sight of documents) that are
    /// not in the trash.
    fn seen(self, sights: &[DocumentSight]) -> Cond {
        match self {
            // The condition of sight is an `any` of the projects: the trash is a condition beside
            // it, never one more branch of it.
            Self::Folders => Cond::all()
                .add(folder_sight_condition(sights))
                .add(Expr::col((FolderRow::Table, FolderRow::DeletedAt)).is_null()),
            Self::Documents => Cond::all()
                .add(document_sight_condition(sights))
                .add(Expr::col((DocumentRow::Table, DocumentRow::DeletedAt)).is_null()),
        }
    }

    /// Where its records have their words: a folder in its name, a document in its name and page
    /// and in the text inside the content of its newest version; only the names for Quick search.
    fn owners(self, only_names: bool) -> Vec<(SimpleExpr, TextOwner, TextScope)> {
        let scope = if only_names {
            TextScope::Source(TextSource::Name)
        } else {
            TextScope::Documents
        };
        match self {
            Self::Folders => vec![(self.id(), TextOwner::Folder, scope)],
            Self::Documents if only_names => vec![(self.id(), TextOwner::Document, scope)],
            Self::Documents => vec![
                (self.id(), TextOwner::Document, scope),
                (
                    Expr::col((DocumentVersionRow::Table, DocumentVersionRow::File)),
                    TextOwner::Content,
                    scope,
                ),
            ],
        }
    }
}

/// The folders and documents that have every word, at most `limit` of each kind after the cursor,
/// each kind in the order of the search.
///
/// # Errors
/// `TooSlow` past the time of a search; `Failed` when the database fails.
pub(crate) async fn search_documents(
    database: &Database,
    search: &DocumentSearch,
) -> Result<Vec<FoundEntry>, SearchFailure> {
    let words = search_words(&search.text);
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let dialect = database.dialect();
    let mut entries = Vec::new();
    for table in [Table::Folders, Table::Documents] {
        let select = hits_select(dialect, search, &words, table);
        let rows = database
            .fetch_all_within(&select, time_left(search.began)?)
            .await
            .map_err(stopped)?;
        for row in &rows {
            entries.push(read_entry(row, table).map_err(failed)?);
        }
    }
    Ok(entries)
}

fn read_entry(row: &Row, table: Table) -> Result<FoundEntry, StoreError> {
    Ok(FoundEntry {
        kind: match table {
            Table::Folders => EntryKind::Folder,
            Table::Documents => EntryKind::from_code(&row.get::<String>(Hit::Kind)?)
                .ok_or(StoreError::Corrupt("the kind of a document"))?,
        },
        id: row.id::<EntityId>(Hit::Id)?,
        address: DocumentAddress::try_from(row.get::<String>(Hit::Address)?)
            .map_err(|_| StoreError::Corrupt("the address of a document"))?,
        name: row.get(Hit::Name)?,
        project: row.id::<ProjectId>(Hit::Project)?,
        parent: row.optional_id::<FolderId>(Hit::Parent)?,
        changed_at: row.time(Hit::ChangedAt)?,
        in_name: row.get::<i64>(Hit::InName)? == 1,
        content: match table {
            Table::Folders => None,
            Table::Documents => row
                .get::<Option<Vec<u8>>>(Hit::Content)?
                .map(|bytes| Digest::from_slice(&bytes).ok_or(StoreError::Corrupt("a file hash")))
                .transpose()?,
        },
    })
}

/// The statement of the hits of one table.
fn hits_select(
    dialect: Dialect,
    search: &DocumentSearch,
    words: &[SearchWord],
    table: Table,
) -> SelectStatement {
    let id = table.id();
    // Whether the name holds every word: always, when only names are searched.
    let name_hit = (!search.only_names).then(|| {
        words_in_any(
            dialect,
            words,
            &[(
                id.clone(),
                match table {
                    Table::Folders => TextOwner::Folder,
                    Table::Documents => TextOwner::Document,
                },
                TextScope::Source(TextSource::Name),
            )],
        )
        .into_iter()
        .fold(Cond::all(), Cond::add)
    });
    let in_name: SimpleExpr = match &name_hit {
        Some(hit) => Expr::case(hit.clone(), 1_i64).finally(0_i64).into(),
        None => Expr::val(1_i64),
    };
    let mut select = Query::select();
    match table {
        Table::Folders => {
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
        Table::Documents => {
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
                .expr_as(
                    Expr::col((DocumentVersionRow::Table, DocumentVersionRow::File)),
                    Hit::Content,
                )
                .from(DocumentRow::Table)
                .left_join(DocumentVersionRow::Table, newest_version_of_document());
        }
    }
    select
        .expr_as(id.clone(), Hit::Id)
        .expr_as(table.changed_at(), Hit::ChangedAt)
        .expr_as(in_name.clone(), Hit::InName)
        .cond_where(table.seen(&search.sight));
    for condition in words_in_any(dialect, words, &table.owners(search.only_names)) {
        select.and_where(condition);
    }
    if let Some(after) = &search.after {
        select.cond_where(after_cursor(after, name_hit, table));
    }
    select
        .order_by_expr(in_name, Order::Desc)
        .order_by_expr(table.changed_at(), Order::Desc)
        .order_by_expr(id, Order::Desc)
        .limit(search.limit);
    select
}

/// The hits that come after the last hit of a page, by the order of the search.
fn after_cursor(after: &HitCursor, name_hit: Option<Cond>, table: Table) -> Cond {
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

/// Where each of the hits a page keeps was found and the piece of text it shows, from the parts of
/// their texts around the first word, in one statement.
///
/// # Errors
/// `TooSlow` past the time of a search; `Failed` when the database fails.
pub(crate) async fn pieces_of(
    database: &Database,
    hits: &[FoundEntry],
    (text, began): (&str, std::time::Instant),
) -> Result<Vec<HitPiece>, SearchFailure> {
    let words = search_words(text);
    let Some(first) = words.first() else {
        return Ok(Vec::new());
    };
    if hits.is_empty() {
        return Ok(Vec::new());
    }
    let select = parts_select(database.dialect(), hits, first);
    let rows = database
        .fetch_all_within(&select, time_left(began)?)
        .await
        .map_err(stopped)?;
    let texts = rows
        .iter()
        .map(read_part)
        .collect::<Result<Vec<_>, _>>()
        .map_err(failed)?;
    Ok(hits
        .iter()
        .map(|hit| found_in(hit, &texts, Some(first)))
        .collect())
}

/// The statement that reads, of every text of the hits that holds the first word, the part from a
/// little before that word: `substr` from where `instr` (SQLite) or `strpos` (PostgreSQL) finds the
/// word after a space, so the database cuts it and no whole text leaves it.
fn parts_select(dialect: Dialect, hits: &[FoundEntry], first: &SearchWord) -> SelectStatement {
    let ids = |document: bool| -> Vec<Vec<u8>> {
        hits.iter()
            .filter(|hit| hit.kind.is_document() == document)
            .map(|hit| hit.id.stored())
            .collect()
    };
    let contents: Vec<Vec<u8>> = hits
        .iter()
        .filter_map(|hit| hit.content.map(|hash| hash.as_bytes().to_vec()))
        .collect();
    let owners = Cond::any()
        .add(Expr::col(TextIndexRow::Folder).is_in(ids(false)))
        .add(Expr::col(TextIndexRow::Document).is_in(ids(true)))
        .add(Expr::col(TextIndexRow::Content).is_in(contents));
    let words = Expr::col(TextIndexRow::Words);
    let spaced = Expr::val(" ").binary(BinOper::Custom("||"), words.clone());
    let word = Expr::val([" ", first.text()].concat());
    let (find, larger) = match dialect {
        Dialect::Sqlite => ("instr", "max"),
        Dialect::Postgres => ("strpos", "greatest"),
    };
    let found = Func::cust(find).arg(spaced).arg(word);
    // PostgreSQL's `substr` takes whole numbers of the type `integer`, not the `bigint` a bound
    // number is.
    let whole = |number: SimpleExpr| Func::cast_as(number, Alias::new("integer"));
    let start: SimpleExpr = whole(
        Func::cust(larger)
            .arg(Expr::val(1))
            .arg(Expr::expr(found).sub(i64::from(PIECE_WINDOW_BEFORE_CHARS)))
            .into(),
    )
    .into();
    let part: SimpleExpr = Func::cust("substr")
        .arg(words.clone())
        .arg(start.clone())
        .arg(whole(Expr::val(i64::from(PIECE_WINDOW_CHARS))))
        .into();
    let mut select = Query::select();
    select
        .columns([
            TextIndexRow::Folder,
            TextIndexRow::Document,
            TextIndexRow::Content,
            TextIndexRow::Source,
        ])
        .expr_as(start, Hit::Start)
        .expr_as(part, Hit::Part)
        .expr_as(Func::char_length(words), Hit::Length)
        .from(TextIndexRow::Table)
        .cond_where(owners)
        .and_where(row_has_word(dialect, first, TextScope::Documents));
    select
}

fn read_part(row: &Row) -> Result<FoundText, StoreError> {
    let owner = if let Some(hash) = row.get::<Option<Vec<u8>>>(TextIndexRow::Content)? {
        TextOwnerId::Content(Digest::from_slice(&hash).ok_or(StoreError::Corrupt("a file hash"))?)
    } else {
        TextOwnerId::Entry(match row.optional_id::<EntityId>(TextIndexRow::Document)? {
            Some(document) => document,
            None => row.id::<EntityId>(TextIndexRow::Folder)?,
        })
    };
    // Whole numbers of the type `integer` on PostgreSQL, as `substr` and `char_length` take and
    // give them.
    let start = i64::from(row.get::<i32>(Hit::Start)?);
    let length = i64::from(row.get::<i32>(Hit::Length)?);
    Ok(FoundText {
        owner,
        source: TextSource::from_code(&row.get::<String>(TextIndexRow::Source)?)
            .ok_or(StoreError::Corrupt("the source of a text"))?,
        words: row.get(Hit::Part)?,
        cut_before: start > 1,
        cut_after: start - 1 + i64::from(PIECE_WINDOW_CHARS) < length,
    })
}

/// The stored contents of the newest versions of documents outside the trash that have no text read
/// from them yet, each once.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn newest_files_without_text(
    database: &Database,
) -> Result<Vec<Digest>, StoreError> {
    let mut read = Query::select();
    read.column(FileTextRow::Hash).from(FileTextRow::Table);
    let mut select = Query::select();
    select
        .distinct()
        .column((DocumentVersionRow::Table, DocumentVersionRow::File))
        .from(DocumentRow::Table)
        .inner_join(DocumentVersionRow::Table, newest_version_of_document())
        .and_where(Expr::col((DocumentRow::Table, DocumentRow::DeletedAt)).is_null())
        .and_where(Expr::col((DocumentVersionRow::Table, DocumentVersionRow::File)).is_not_null())
        .and_where(
            Expr::col((DocumentVersionRow::Table, DocumentVersionRow::File)).not_in_subquery(read),
        );
    database
        .fetch_all(&select)
        .await?
        .iter()
        .map(|row| {
            Digest::from_slice(&row.get::<Vec<u8>>(DocumentVersionRow::File)?)
                .ok_or(StoreError::Corrupt("a file hash"))
        })
        .collect()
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
    // The lock the hold-back of a content takes before it forgets the text: whichever comes second
    // sees what the first did.
    transaction.advisory_lock(LockClass::TextIndex, 0).await?;
    let hash = text.hash.as_bytes().to_vec();
    // Content held back while the child read it keeps no text (ADR-0052, decision 3).
    let mut held = Query::select();
    held.expr(Expr::val(1))
        .from(FileCheckRow::Table)
        .and_where(Expr::col(FileCheckRow::Hash).eq(hash.clone()))
        .and_where(Expr::col(FileCheckRow::State).eq(CheckState::HeldBack.code()));
    let mut row = Query::select();
    row.expr(Expr::val(hash))
        .expr(Expr::val(text.text.clone()))
        .expr(Expr::val(to_micros(text.read_at)))
        .and_where(Expr::exists(held).not());
    let mut insert = Query::insert();
    insert
        .into_table(FileTextRow::Table)
        .columns([FileTextRow::Hash, FileTextRow::Text, FileTextRow::ReadAt])
        .select_from(row)
        .map_err(|_| StoreError::Corrupt("the text of a file"))?
        .on_conflict(
            OnConflict::column(FileTextRow::Hash)
                .do_nothing()
                .to_owned(),
        );
    transaction.execute(&insert).await?;
    reindex_contents(&mut transaction, &[text.hash]).await?;
    transaction.commit().await
}

#[cfg(any(test, feature = "testing"))]
impl Database {
    /// For the tests: how many rows of the text index hold the text inside files, and how many
    /// texts read from files are kept.
    ///
    /// # Errors
    /// Fails when the database fails.
    pub async fn file_text_rows(&self) -> Result<(usize, usize), StoreError> {
        let mut rows = Query::select();
        rows.column(TextIndexRow::Id)
            .from(TextIndexRow::Table)
            .and_where(Expr::col(TextIndexRow::Content).is_not_null());
        let mut texts = Query::select();
        texts.column(FileTextRow::Hash).from(FileTextRow::Table);
        Ok((
            self.fetch_all(&rows).await?.len(),
            self.fetch_all(&texts).await?.len(),
        ))
    }

    /// For the tests: forgets every text read from files, with its rows of the index, as a
    /// database whose files were stored before their text was read for search.
    ///
    /// # Errors
    /// Fails when the database fails.
    pub async fn forget_file_texts_for_tests(&self) -> Result<(), StoreError> {
        let mut transaction = self.begin().await?;
        let mut rows = Query::delete();
        rows.from_table(TextIndexRow::Table)
            .and_where(Expr::col(TextIndexRow::Content).is_not_null());
        transaction.execute(&rows).await?;
        transaction
            .execute(&Query::delete().from_table(FileTextRow::Table).to_owned())
            .await?;
        transaction.commit().await
    }
}

#[cfg(test)]
mod tests {
    use bb_core::id::SequentialIds;
    use bb_testing::{TestResult, each_database};

    use super::*;
    use crate::search::SEARCH_TIME;
    use crate::test_support::at;

    // The statements of one search share its time: a search whose time is over runs none of them
    // and answers too slow (SEC-17), as a step of the relation map does.
    #[tokio::test]
    async fn sec_17_a_search_of_documents_past_its_time_answers_too_slow() -> TestResult {
        each_database("documents_too_slow", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate(at(0)).await?;
            let mut ids = SequentialIds::default();
            let late = std::time::Instant::now()
                .checked_sub(SEARCH_TIME)
                .ok_or("the clock started too short a time ago")?;
            let search = DocumentSearch {
                text: "beacon".to_owned(),
                sight: vec![DocumentSight {
                    project: ProjectId::generate(&mut ids)?,
                    hidden_folders: std::collections::BTreeSet::new(),
                    hidden_documents: std::collections::BTreeSet::new(),
                }],
                only_names: false,
                after: None,
                limit: 5,
                began: late,
            };
            assert_eq!(
                search_documents(&database, &search).await.err(),
                Some(SearchFailure::TooSlow)
            );
            let in_time = DocumentSearch {
                began: std::time::Instant::now(),
                ..search
            };
            assert_eq!(search_documents(&database, &in_time).await, Ok(Vec::new()));
            Ok(())
        })
        .await
    }

    // The folders above the hits are read within the time of the search too.
    #[tokio::test]
    async fn sec_17_the_folders_above_the_hits_past_the_time_answer_too_slow() -> TestResult {
        use bb_app::documents::{DocumentStore as _, TreeOf};
        use bb_core::id::FolderId;
        each_database("documents_folders_too_slow", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate(at(0)).await?;
            let folder = tempfile::tempdir()?;
            let keys = std::sync::Arc::new(database.open_keys(&folder.path().join("keys")).await?);
            let seal = crate::anchor::LogSeal::new(&keys, folder.path().join("head.log"));
            let storage = crate::AuthStorage::new(database, keys, seal);
            let mut ids = SequentialIds::default();
            let sights = [DocumentSight {
                project: ProjectId::generate(&mut ids)?,
                hidden_folders: std::collections::BTreeSet::new(),
                hidden_documents: std::collections::BTreeSet::new(),
            }];
            let late = std::time::Instant::now()
                .checked_sub(SEARCH_TIME)
                .ok_or("the clock started too short a time ago")?;
            let parent = vec![FolderId::generate(&mut ids)?];
            assert_eq!(
                storage
                    .folders_above(parent.clone(), TreeOf::Live, (&sights, late))
                    .await
                    .err(),
                Some(SearchFailure::TooSlow)
            );
            let in_time = storage
                .folders_above(parent, TreeOf::Live, (&sights, std::time::Instant::now()))
                .await;
            assert_eq!(in_time, Ok(Vec::new()));
            Ok(())
        })
        .await
    }

    // The child read the text while the content was given; the check held the content back before
    // the text was kept: it is not kept, and no row of the index holds it.
    #[tokio::test]
    async fn att_05_a_text_read_while_its_content_was_held_back_is_not_kept() -> TestResult {
        use crate::schema::StoredFileRow;
        use bb_app::documents::DocumentStore as _;
        use bb_app::files::FileCheckStore as _;
        use bb_core::file_check::{FileCheck, ScannerText};
        use bb_core::text_index::FileText;
        each_database("documents_text_held_back", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate(at(0)).await?;
            let folder = tempfile::tempdir()?;
            let keys = std::sync::Arc::new(database.open_keys(&folder.path().join("keys")).await?);
            let seal = crate::anchor::LogSeal::new(&keys, folder.path().join("head.log"));
            let storage = crate::AuthStorage::new(database.clone(), keys, seal);
            let (held, given) = (
                Digest::from_slice(&[3; 32]).ok_or("a hash")?,
                Digest::from_slice(&[4; 32]).ok_or("a hash")?,
            );
            for hash in [held, given] {
                let mut stored = Query::insert();
                stored
                    .into_table(StoredFileRow::Table)
                    .columns([
                        StoredFileRow::Hash,
                        StoredFileRow::Size,
                        StoredFileRow::MediaType,
                        StoredFileRow::Preview,
                        StoredFileRow::CreatedAt,
                    ])
                    .values([
                        Expr::val(hash.as_bytes().to_vec()),
                        Expr::val(4_i64),
                        Expr::val("application/octet-stream"),
                        Expr::val("without"),
                        Expr::val(0_i64),
                    ])?;
                database.execute(&stored).await?;
            }
            let scanner = ScannerText::new("ClamAV 1.4").ok_or("a version")?;
            let finding = ScannerText::new("Test.Harmful").ok_or("a finding")?;
            storage
                .put_file_check(&FileCheck::answered(held, Some(finding), scanner, at(1)))
                .await?;
            for hash in [held, given] {
                storage
                    .store_file_text(&FileText {
                        hash,
                        text: Some("secret plans".to_owned()),
                        read_at: at(2),
                    })
                    .await?;
            }
            assert_eq!(storage.file_text(held).await?, None);
            assert!(storage.file_text(given).await?.is_some());
            assert_eq!(database.file_text_rows().await?, (1, 1));
            Ok(())
        })
        .await
    }
}
