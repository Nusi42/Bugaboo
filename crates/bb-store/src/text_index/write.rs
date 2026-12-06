//! Keeping the index: the texts of some issues as they are stored now are prepared and written in
//! place of the rows the issues had. Reading the same event again, a reader that stops half way and
//! the rebuild all do exactly this, so each is idempotent and they cannot disagree.
//!
//! What leaves the index: a trashed issue (all its rows), a trashed comment, a trashed file, and a
//! file on a trashed comment. A restored one comes back at the next run, because its issue is
//! read again.
//!
//! Many issues are read in one go (a few statements for the whole batch, not for each issue), so
//! the rebuild of a large database and a reader that has fallen behind do not cost a statement
//! for every text.

use std::collections::BTreeMap;

use bb_core::event::RecordKind;
use bb_core::id::{CommentId, EntityId, FieldId, IssueId};
use bb_core::own_fields::FieldType;
use bb_core::text_index::TextSource;
use bb_core::text_words::prepare_joined;
use sea_query::{Expr, ExprTrait as _, Order, Query, SimpleExpr};

use crate::db::{
    Database, Dialect, Reader, STATEMENT_ITEMS, StoredId as _, Transaction, rows_per_insert,
};
use crate::error::StoreError;
use crate::locks::LockClass;
use crate::schema::{
    AttachmentRow, CommentRow, FieldRow, FieldValueRow, IssueRow, TextIndexExtra, TextIndexRow,
};

/// How many issues one step reads and writes: the four reads and the delete of a step bind the
/// issues once each, and the answers (comments, files, fields) are not bound, so a step is far
/// below the limit of what a statement binds and still few enough to commit often. The reindex of
/// the reader (at most one batch of events) and each step of the rebuild use it.
pub(super) const ISSUES_PER_STEP: usize = 500;

/// The texts to index, by issue.
type Texts = BTreeMap<[u8; 16], Vec<Text>>;

/// One text to index, as a person typed it.
struct Text {
    source: TextSource,
    source_ref: EntityId,
    raw: String,
}

/// The ids as the values a statement binds.
fn bound(issues: &[IssueId]) -> Vec<Vec<u8>> {
    issues.iter().map(|issue| issue.stored()).collect()
}

/// The texts of these issues as they are stored now, by issue. An issue that is not there or is
/// in the trash has no entry.
async fn texts_of(reader: &mut impl Reader, issues: &[IssueId]) -> Result<Texts, StoreError> {
    let mut texts = Texts::new();
    let mut select = Query::select();
    select
        .columns([IssueRow::Id, IssueRow::Title, IssueRow::Description])
        .from(IssueRow::Table)
        .and_where(Expr::col(IssueRow::Id).is_in(bound(issues)))
        .and_where(Expr::col(IssueRow::DeletedAt).is_null());
    for row in reader.fetch_all(&select).await? {
        let issue = row.id::<IssueId>(IssueRow::Id)?;
        let own = EntityId::from(issue);
        texts.insert(
            issue.to_stored(),
            vec![
                Text {
                    source: TextSource::Title,
                    source_ref: own,
                    raw: row.get(IssueRow::Title)?,
                },
                Text {
                    source: TextSource::Description,
                    source_ref: own,
                    raw: row.get(IssueRow::Description)?,
                },
            ],
        );
    }
    // Only the issues that are there and not in the trash, from here on.
    let live: Vec<Vec<u8>> = texts.keys().map(|issue| issue.to_vec()).collect();
    if live.is_empty() {
        return Ok(texts);
    }

    comments_of(reader, &live, &mut texts).await?;
    files_of(reader, &live, &mut texts).await?;
    fields_of(reader, &live, &mut texts).await?;
    Ok(texts)
}

/// The comments that are not in the trash.
async fn comments_of(
    reader: &mut impl Reader,
    live: &[Vec<u8>],
    texts: &mut Texts,
) -> Result<(), StoreError> {
    let mut select = Query::select();
    select
        .columns([CommentRow::Issue, CommentRow::Id, CommentRow::Text])
        .from(CommentRow::Table)
        .and_where(Expr::col(CommentRow::Issue).is_in(live.to_vec()))
        .and_where(Expr::col(CommentRow::DeletedAt).is_null())
        .order_by(CommentRow::Id, Order::Asc);
    for row in reader.fetch_all(&select).await? {
        let issue = row.id::<IssueId>(CommentRow::Issue)?;
        push(
            texts,
            issue,
            Text {
                source: TextSource::Comment,
                source_ref: row.id::<CommentId>(CommentRow::Id)?.into(),
                raw: row.get(CommentRow::Text)?,
            },
        );
    }
    Ok(())
}

/// The names of the files that are not in the trash, unless their comment is.
async fn files_of(
    reader: &mut impl Reader,
    live: &[Vec<u8>],
    texts: &mut Texts,
) -> Result<(), StoreError> {
    // A file on a comment in the trash is gone with the comment.
    let mut select = Query::select();
    select
        .columns([
            (AttachmentRow::Table, AttachmentRow::Issue),
            (AttachmentRow::Table, AttachmentRow::Id),
            (AttachmentRow::Table, AttachmentRow::Name),
        ])
        .from(AttachmentRow::Table)
        .left_join(
            CommentRow::Table,
            Expr::col((CommentRow::Table, CommentRow::Id))
                .equals((AttachmentRow::Table, AttachmentRow::Comment)),
        )
        .and_where(Expr::col((AttachmentRow::Table, AttachmentRow::Issue)).is_in(live.to_vec()))
        .and_where(Expr::col((AttachmentRow::Table, AttachmentRow::DeletedAt)).is_null())
        .and_where(Expr::col((CommentRow::Table, CommentRow::DeletedAt)).is_null())
        .order_by((AttachmentRow::Table, AttachmentRow::Id), Order::Asc);
    for row in reader.fetch_all(&select).await? {
        push(
            texts,
            row.id::<IssueId>(AttachmentRow::Issue)?,
            Text {
                source: TextSource::File,
                source_ref: row.id(AttachmentRow::Id)?,
                raw: row.get(AttachmentRow::Name)?,
            },
        );
    }
    Ok(())
}

/// The own long-text fields.
async fn fields_of(
    reader: &mut impl Reader,
    live: &[Vec<u8>],
    texts: &mut Texts,
) -> Result<(), StoreError> {
    let mut select = Query::select();
    select
        .columns([
            (FieldValueRow::Table, FieldValueRow::EntityId),
            (FieldValueRow::Table, FieldValueRow::Field),
            (FieldValueRow::Table, FieldValueRow::ValueText),
        ])
        .from(FieldValueRow::Table)
        .inner_join(
            FieldRow::Table,
            Expr::col((FieldRow::Table, FieldRow::Id))
                .equals((FieldValueRow::Table, FieldValueRow::Field)),
        )
        .and_where(
            Expr::col((FieldValueRow::Table, FieldValueRow::EntityKind))
                .eq(RecordKind::Issue.code()),
        )
        .and_where(Expr::col((FieldValueRow::Table, FieldValueRow::EntityId)).is_in(live.to_vec()))
        .and_where(Expr::col((FieldRow::Table, FieldRow::Kind)).eq(FieldType::LongText.code()))
        .and_where(Expr::col((FieldValueRow::Table, FieldValueRow::ValueText)).is_not_null())
        .order_by((FieldValueRow::Table, FieldValueRow::Field), Order::Asc);
    for row in reader.fetch_all(&select).await? {
        push(
            texts,
            row.id::<IssueId>(FieldValueRow::EntityId)?,
            Text {
                source: TextSource::Field,
                source_ref: row.id::<FieldId>(FieldValueRow::Field)?.into(),
                raw: row.get(FieldValueRow::ValueText)?,
            },
        );
    }
    Ok(())
}

fn push(texts: &mut Texts, issue: IssueId, text: Text) {
    if let Some(list) = texts.get_mut(&issue.to_stored()) {
        list.push(text);
    }
}

/// Makes the rows of these issues what their stored texts say now. An issue in the trash, or one
/// that is not there, has no rows afterwards.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn reindex_issues(
    transaction: &mut Transaction,
    issues: &[IssueId],
) -> Result<(), StoreError> {
    if issues.is_empty() {
        return Ok(());
    }
    // Writers go one after the other: what one read is what the next one finds committed.
    transaction.advisory_lock(LockClass::TextIndex, 0).await?;
    for chunk in issues.chunks(ISSUES_PER_STEP) {
        let texts = texts_of(transaction, chunk).await?;
        let mut delete = Query::delete();
        delete
            .from_table(TextIndexRow::Table)
            .and_where(Expr::col(TextIndexRow::Issue).is_in(bound(chunk)));
        transaction.execute(&delete).await?;
        let mut rows: Vec<(IssueId, TextSource, EntityId, String)> = Vec::new();
        for (issue, list) in texts {
            let issue = IssueId::from_stored(issue)
                .map_err(|_| StoreError::Corrupt("an issue of the text index"))?;
            for text in list {
                let words = prepare_joined(&text.raw);
                if !words.is_empty() {
                    rows.push((issue, text.source, text.source_ref, words));
                }
            }
        }
        issue_rows(transaction, &rows).await?;
    }
    Ok(())
}

/// Deletes the rows of these comments, whatever issue they were on: a removal that deleted the
/// comments makes the index forget them before their issues are made again.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn forget_comments(
    transaction: &mut Transaction,
    comments: &[CommentId],
) -> Result<(), StoreError> {
    if comments.is_empty() {
        return Ok(());
    }
    transaction.advisory_lock(LockClass::TextIndex, 0).await?;
    for chunk in comments.chunks(STATEMENT_ITEMS) {
        let mut delete = Query::delete();
        delete
            .from_table(TextIndexRow::Table)
            .and_where(Expr::col(TextIndexRow::Source).eq(TextSource::Comment.code()))
            .and_where(
                Expr::col(TextIndexRow::SourceRef)
                    .is_in(chunk.iter().map(|comment| comment.stored())),
            );
        transaction.execute(&delete).await?;
    }
    Ok(())
}

/// Lets SQLite go of the old text of the index after a removal (M5-F52): the index merges its
/// segments into one, so no segment keeps the words of a deleted row, and the write-ahead log, which
/// still holds the old pages, is folded back into the database and emptied
/// (`Database::empty_write_ahead_log`). With `secure_delete` on every connection (`sqlite_open`),
/// the pages freed meanwhile hold zeros. PostgreSQL has no such step: it keeps no segments, and the
/// space of deleted rows is taken back by its own vacuum, which no step of a job can make overwrite
/// them.
///
/// # Errors
/// Fails when the database fails.
pub(crate) async fn compact_text_index(database: &Database) -> Result<(), StoreError> {
    if database.dialect() != Dialect::Sqlite {
        return Ok(());
    }
    let mut transaction = database.begin().await?;
    transaction.advisory_lock(LockClass::TextIndex, 0).await?;
    // FTS5 takes its commands as a row of the column that has the name of the table.
    let mut optimize = Query::insert();
    optimize
        .into_table(TextIndexExtra::Fts)
        .columns([TextIndexExtra::Fts])
        .values([Expr::val("optimize")])
        .map_err(|_| StoreError::Corrupt("the command of the text index"))?;
    transaction.execute(&optimize).await?;
    transaction.commit().await?;
    database.empty_write_ahead_log().await
}

/// Adds rows, as many to a statement as one may bind.
async fn issue_rows(
    transaction: &mut Transaction,
    rows: &[(IssueId, TextSource, EntityId, String)],
) -> Result<(), StoreError> {
    let rows: Vec<IndexRow> = rows
        .iter()
        .map(|(issue, source, source_ref, words)| IndexRow {
            owners: vec![Expr::val(issue.stored())],
            source: *source,
            source_ref: source_ref.stored(),
            words: words.clone(),
        })
        .collect();
    insert_rows(transaction, &[TextIndexRow::Issue], &rows).await
}

/// One row of the index to write: the values of its owner columns, where its text comes from, the
/// record it comes from and its prepared words.
pub(super) struct IndexRow {
    pub(super) owners: Vec<SimpleExpr>,
    pub(super) source: TextSource,
    pub(super) source_ref: Vec<u8>,
    pub(super) words: String,
}

/// The one writer of the rows of the index: rows whose owner is named by the columns `owners`
/// (the issue; or the folder, the document and the content), as many to a statement as one may
/// bind. The rows of issues name only their issue, so a database before the documents came is
/// written as it was.
pub(super) async fn insert_rows(
    transaction: &mut Transaction,
    owners: &[TextIndexRow],
    rows: &[IndexRow],
) -> Result<(), StoreError> {
    let columns: Vec<TextIndexRow> = owners
        .iter()
        .copied()
        .chain([
            TextIndexRow::Source,
            TextIndexRow::SourceRef,
            TextIndexRow::Words,
        ])
        .collect();
    for chunk in rows.chunks(rows_per_insert(columns.len())) {
        let mut insert = Query::insert();
        insert
            .into_table(TextIndexRow::Table)
            .columns(columns.iter().copied());
        for row in chunk {
            let values = row.owners.iter().cloned().chain([
                Expr::val(row.source.code()),
                Expr::val(row.source_ref.clone()),
                Expr::val(row.words.as_str()),
            ]);
            insert
                .values(values)
                .map_err(|_| StoreError::Corrupt("a row of the text index"))?;
        }
        transaction.execute(&insert).await?;
    }
    Ok(())
}

/// Adds the row of one text to the index, as a test of the search needs it: the text is prepared
/// the way the real reader prepares it. For a test that needs a row without the stored text
/// behind it; the real index is made by [`reindex_issues`].
///
/// # Errors
/// Fails when the database fails.
#[cfg(any(test, feature = "testing"))]
pub async fn index_text(
    transaction: &mut Transaction,
    issue: IssueId,
    source: TextSource,
    source_ref: EntityId,
    raw: &str,
) -> Result<(), StoreError> {
    issue_rows(
        transaction,
        &[(issue, source, source_ref, prepare_joined(raw))],
    )
    .await
}
