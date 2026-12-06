//! The adapter of the index port (`bb_app::text_index::TextIndexStore`): the events the consumer
//! has not read, the update of the rows and the place the consumer has come to (ISS-13,
//! ADR-0007), and the rebuild from the stored texts.
//!
//! The rows of an issue, a folder or a document are made from its texts as they are stored when the
//! consumer runs, in the same transaction that moves the place of the consumer, so a consumer that
//! stops reads the same events again and makes the same rows. Which issue a comment or a file
//! belongs to is looked up for a whole batch at once.

use std::collections::BTreeSet;

use bb_app::text_index::{TextIndexStore, Touched};
use bb_core::event::DomainEvent;
use bb_core::id::{DocumentId, FolderId, IssueId};
use bb_core::text_index::{CONSUMER, REBUILD_WANTED};
use jiff::Timestamp;
use sea_query::{Expr, ExprTrait as _, Query};

use super::documents::{
    rebuild_documents, rebuild_table, reindex_documents, reindex_folder_trees, reindex_folders,
};
use super::write::reindex_issues;
use crate::auth::AuthStorage;
use crate::db::{Database, STATEMENT_ITEMS, StoredId as _, Transaction};
use crate::error::StoreError;
use crate::events::{OUTBOX_HEAD, consumer_name, outbox_move};
use crate::rows::to_micros;
use crate::schema::{AttachmentRow, CommentRow, IssueRow, OutboxPosition};

/// The issues a batch of events touches: the ones named, and the issues of the comments and files
/// named (two statements for the batch, not one for each).
async fn issues_of(
    transaction: &mut Transaction,
    touched: &[Touched],
) -> Result<Vec<IssueId>, StoreError> {
    let mut issues: BTreeSet<[u8; 16]> = BTreeSet::new();
    let (mut comments, mut files) = (Vec::new(), Vec::new());
    for one in touched {
        match one {
            Touched::Issue(issue) => {
                issues.insert(issue.to_stored());
            }
            Touched::Comment(comment) => comments.push(comment.stored()),
            Touched::File(file) => files.push(file.stored()),
            Touched::Document(_) | Touched::Folder { .. } => {}
        }
    }
    let kinds = (CommentRow::Table, CommentRow::Id, CommentRow::Issue);
    issues_of_records(transaction, kinds, &comments, &mut issues).await?;
    let kinds = (
        AttachmentRow::Table,
        AttachmentRow::Id,
        AttachmentRow::Issue,
    );
    issues_of_records(transaction, kinds, &files, &mut issues).await?;
    issues
        .into_iter()
        .map(|bytes| {
            IssueId::from_stored(bytes)
                .map_err(|_| StoreError::Corrupt("an issue of the text index"))
        })
        .collect()
}

/// What of the documents a batch of events touches, each once.
#[derive(Default)]
struct DocumentsTouched {
    documents: BTreeSet<DocumentId>,
    /// Folders renamed or moved: their own name only.
    folders: BTreeSet<FolderId>,
    /// Folders that went into the trash or came back: with everything inside them.
    trees: BTreeSet<FolderId>,
}

fn documents_of(touched: &[Touched]) -> DocumentsTouched {
    let mut found = DocumentsTouched::default();
    for one in touched {
        match *one {
            Touched::Document(document) => {
                found.documents.insert(document);
            }
            Touched::Folder {
                folder,
                with_what_it_holds,
            } => {
                if with_what_it_holds {
                    found.trees.insert(folder);
                } else {
                    found.folders.insert(folder);
                }
            }
            Touched::Issue(_) | Touched::Comment(_) | Touched::File(_) => {}
        }
    }
    found
}

/// The issues of the records with these IDs, from the table of one kind of record (comments or
/// attachments; `columns` are its table, its ID and its issue): one statement for each chunk of
/// the list, added to `issues`.
async fn issues_of_records<C: sea_query::Iden + Copy + 'static>(
    transaction: &mut Transaction,
    columns: (C, C, C),
    ids: &[Vec<u8>],
    issues: &mut BTreeSet<[u8; 16]>,
) -> Result<(), StoreError> {
    let (table, id, issue) = columns;
    for chunk in ids.chunks(STATEMENT_ITEMS) {
        let mut select = Query::select();
        select
            .column(issue)
            .from(table)
            .and_where(Expr::col(id).is_in(chunk.to_vec()));
        for row in transaction.fetch_all(&select).await? {
            issues.insert(row.id::<IssueId>(issue)?.to_stored());
        }
    }
    Ok(())
}

impl TextIndexStore for AuthStorage {
    async fn text_index_events(&self, limit: u64) -> Result<Vec<(i64, DomainEvent)>, StoreError> {
        self.database().outbox_events(CONSUMER, limit).await
    }

    async fn store_text_index(
        &self,
        touched: &[Touched],
        position: i64,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        let mut transaction = self.database().begin().await?;
        let issues = issues_of(&mut transaction, touched).await?;
        reindex_issues(&mut transaction, &issues).await?;
        let found = documents_of(touched);
        let folders: Vec<FolderId> = found.folders.into_iter().collect();
        let trees: Vec<FolderId> = found.trees.into_iter().collect();
        let documents: Vec<DocumentId> = found.documents.into_iter().collect();
        reindex_folders(&mut transaction, &folders).await?;
        reindex_folder_trees(&mut transaction, &trees).await?;
        reindex_documents(&mut transaction, &documents).await?;
        outbox_move(&mut transaction, &consumer_name(CONSUMER)?, position, now).await?;
        transaction.commit().await
    }

    async fn rebuild_text_index(&self, now: Timestamp) -> Result<u64, StoreError> {
        let database = self.database();
        // The head first: what is committed after it is read as an event afterwards, and what is
        // committed before it is in the stored texts the rebuild reads.
        let head = database
            .outbox_position(&consumer_name(OUTBOX_HEAD)?)
            .await?;
        let read = rebuild_pages(database).await?;
        // The folders and documents are made again with the issues; the count stays the issues'.
        rebuild_documents(database).await?;
        move_reader_to(database, head, now).await?;
        Ok(read)
    }

    async fn rebuild_text_index_if_wanted(
        &self,
        now: Timestamp,
    ) -> Result<Option<u64>, StoreError> {
        let wanted = self
            .database()
            .outbox_position(&consumer_name(CONSUMER)?)
            .await?
            == REBUILD_WANTED;
        if wanted {
            self.rebuild_text_index(now).await.map(Some)
        } else {
            Ok(None)
        }
    }
}

/// Makes the rows of every issue what the stored texts say now, a page of issues and a
/// transaction at a time, without moving the place of the reader. Returns how many issues it
/// read.
async fn rebuild_pages(database: &Database) -> Result<u64, StoreError> {
    rebuild_table(database, (IssueRow::Table, IssueRow::Id), |tx, ids| {
        Box::pin(async move {
            let ids = ids
                .into_iter()
                .map(IssueId::read)
                .collect::<Result<Vec<_>, _>>()?;
            reindex_issues(tx, &ids).await
        })
    })
    .await
}

/// Puts the place of the reader at `head`, if that is further than where it is, and clears the mark
/// (`REBUILD_WANTED`, the largest place there is). A reader that has gone past the head by itself
/// stays where it is: everything up to the head is in the rows the rebuild made, and a place that
/// only ever moves on cannot make an event be read twice or skipped.
pub(super) async fn move_reader_to(
    database: &Database,
    head: i64,
    now: Timestamp,
) -> Result<(), StoreError> {
    let consumer = consumer_name(CONSUMER)?;
    let mut transaction = database.begin().await?;
    let mut clear = Query::update();
    clear
        .table(OutboxPosition::Table)
        .value(OutboxPosition::Position, head)
        .value(OutboxPosition::UpdatedAt, to_micros(now))
        .and_where(Expr::col(OutboxPosition::Consumer).eq(consumer.as_str()))
        .and_where(Expr::col(OutboxPosition::Position).eq(REBUILD_WANTED));
    transaction.execute(&clear).await?;
    outbox_move(&mut transaction, &consumer, head, now).await?;
    transaction.commit().await
}
