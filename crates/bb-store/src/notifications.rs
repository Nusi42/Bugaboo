//! The adapter of the notifications port (`bb_app::notifications::NotificationStore`): the rows the
//! reader builds from the events, the place it has come to, and the e-mail that waits (NTF-01,
//! NTF-02, ADR-0007, ADR-0033).
//!
//! A row is stored once for each person and key (`ON CONFLICT DO NOTHING`), the jobs that send
//! their e-mail are queued in the same transaction, and the place of the reader moves on after
//! that. A reader that stops between the two reads the same events again and finds its rows made,
//! so nothing is doubled and nothing is lost.

use bb_app::jobs::{JOB_ATTEMPTS_MAX, QueuedJob};
use bb_app::notifications::NotificationStore;
use bb_core::event::{DomainEvent, FieldChange};
use bb_core::id::{EntityId, EventId, IssueId, NotificationId, UserId};
use bb_core::mail::PASSWORD_SECRET;
use bb_core::notification::{
    CONSUMER, MailBatch, MailState, Notification, NotificationFilter, NotificationKind, Once,
};
use bb_core::technical::TechnicalName;
use jiff::Timestamp;
use sea_query::{Condition, Expr, ExprTrait as _, OnConflict, Order, Query, SubQueryStatement};
use zeroize::Zeroizing;

use crate::auth::AuthStorage;
use crate::db::{Database, Row, StoredId, Transaction, rows_per_insert, to_micros};
use crate::error::{SecretProblem, StoreError};
use crate::events::{consumer_name, outbox_move};
use crate::jobs::{NewJob, enqueue};
use crate::keeping::delete_limited;
use crate::schema::{DocumentRow, NotificationRow};
use crate::walk_index::{Indexed, Written, index_rows};

fn password_name() -> Result<TechnicalName, StoreError> {
    TechnicalName::new(PASSWORD_SECRET).map_err(|_| StoreError::Corrupt("the name of a secret"))
}

fn columns() -> [NotificationRow; 12] {
    [
        NotificationRow::Id,
        NotificationRow::Recipient,
        NotificationRow::Kind,
        NotificationRow::Issue,
        NotificationRow::Event,
        NotificationRow::Once,
        NotificationRow::Record,
        NotificationRow::By,
        NotificationRow::At,
        NotificationRow::Changes,
        NotificationRow::InApp,
        NotificationRow::Mail,
    ]
}

fn select() -> sea_query::SelectStatement {
    let mut select = Query::select();
    select
        .columns(columns())
        .column(NotificationRow::ReadAt)
        .from(NotificationRow::Table);
    select
}

fn read_notification(row: &Row) -> Result<Notification, StoreError> {
    let changes: Vec<FieldChange> =
        serde_json::from_str(&row.get::<String>(NotificationRow::Changes)?)
            .map_err(|_| StoreError::Corrupt("the changes of a notification"))?;
    Ok(Notification {
        id: row.id::<NotificationId>(NotificationRow::Id)?,
        recipient: row.id::<UserId>(NotificationRow::Recipient)?,
        kind: NotificationKind::from_code(&row.get::<String>(NotificationRow::Kind)?)
            .ok_or(StoreError::Corrupt("a kind of notification"))?,
        issue: row.optional_id::<IssueId>(NotificationRow::Issue)?,
        event: row.id::<EventId>(NotificationRow::Event)?,
        once: Once::of_key(&row.get::<String>(NotificationRow::Once)?)
            .ok_or(StoreError::Corrupt("the key of a notification"))?,
        record: row.optional_id::<EntityId>(NotificationRow::Record)?,
        by: row.optional_id::<UserId>(NotificationRow::By)?,
        at: row.time(NotificationRow::At)?,
        changes,
        in_app: row.get(NotificationRow::InApp)?,
        mail: MailState::from_code(&row.get::<String>(NotificationRow::Mail)?)
            .ok_or(StoreError::Corrupt("where an e-mail is"))?,
        read_at: row.optional_time(NotificationRow::ReadAt)?,
    })
}

/// The time of the event of the row `before` of the person, as a part of a statement.
fn time_of(recipient: UserId, before: NotificationId) -> Expr {
    let mut time = Query::select();
    time.column(NotificationRow::At)
        .from(NotificationRow::Table)
        .and_where(Expr::col(NotificationRow::Recipient).eq(recipient.stored()))
        .and_where(Expr::col(NotificationRow::Id).eq(before.stored()));
    Expr::SubQuery(None, Box::new(SubQueryStatement::SelectStatement(time)))
}

/// The rows that come after `before` in the list, newest first by the time of the event and then
/// by the ID: an earlier event, or one of the same moment with a smaller ID. One comparison of the
/// pair, so the index (person, time, ID) seeks to the place; no row there gives an empty page.
fn after_in_the_list(recipient: UserId, before: NotificationId) -> Expr {
    Expr::tuple([
        Expr::col(NotificationRow::At),
        Expr::col(NotificationRow::Id),
    ])
    .lt(Expr::tuple([
        time_of(recipient, before),
        Expr::val(before.stored()),
    ]))
}

fn ids_of(ids: &[NotificationId]) -> Vec<Vec<u8>> {
    ids.iter().map(|id| id.stored()).collect()
}

/// Stores one notification unless the person has it already. Returns whether it was stored.
/// Writes the rows, as many in one statement as the database takes; a row whose person and key are
/// there already is left out (`Once`).
async fn insert(transaction: &mut Transaction, rows: &[Notification]) -> Result<(), StoreError> {
    for chunk in rows.chunks(rows_per_insert(columns().len())) {
        let changes = chunk
            .iter()
            .map(|row| serde_json::to_string(&row.changes))
            .collect::<Result<Vec<String>, _>>()?;
        let mut insert = Query::insert();
        insert.into_table(NotificationRow::Table).columns(columns());
        for (row, changes) in chunk.iter().zip(&changes) {
            insert
                .values([
                    Expr::val(row.id.stored()),
                    Expr::val(row.recipient.stored()),
                    Expr::val(row.kind.code()),
                    Expr::val(row.issue.map(StoredId::stored)),
                    Expr::val(row.event.stored()),
                    Expr::val(row.once.key()),
                    Expr::val(row.record.map(StoredId::stored)),
                    Expr::val(row.by.map(StoredId::stored)),
                    Expr::val(to_micros(row.at)),
                    Expr::val(changes.clone()),
                    Expr::val(row.in_app),
                    Expr::val(row.mail.code()),
                ])
                .map_err(|_| StoreError::Corrupt("a notification"))?;
        }
        insert
            .on_conflict(
                OnConflict::columns([NotificationRow::Recipient, NotificationRow::Once])
                    .do_nothing()
                    .to_owned(),
            )
            .returning_col(NotificationRow::Id);
        // Only the rows that were written get their index: one the person had is left out.
        let stored: Vec<Vec<u8>> = transaction
            .fetch_all(&insert)
            .await?
            .iter()
            .map(|row| row.get(NotificationRow::Id))
            .collect::<Result<_, _>>()?;
        let written: Vec<Written<'_>> = chunk
            .iter()
            .zip(&changes)
            .filter(|(row, _)| stored.contains(&row.id.stored()))
            .map(|(row, changes)| Written {
                key: vec![row.id.stored()],
                texts: vec![changes.as_str()],
            })
            .collect();
        index_rows(transaction, Indexed::Notification, &written).await?;
    }
    Ok(())
}

impl Database {
    /// Every notification a person has, whatever the filter: what a check of a run of many people
    /// compares with what they may see.
    ///
    /// # Errors
    /// Fails when the database fails or a row is unreadable.
    #[cfg(any(test, feature = "testing"))]
    pub async fn stored_notifications(
        &self,
        recipient: UserId,
    ) -> Result<Vec<Notification>, StoreError> {
        let mut select = select();
        select
            .and_where(Expr::col(NotificationRow::Recipient).eq(recipient.stored()))
            .order_by(NotificationRow::Id, Order::Asc);
        self.fetch_all(&select)
            .await?
            .iter()
            .map(read_notification)
            .collect()
    }
}

/// The notifications past their keep period at the cutoff `before`: what the purge deletes, and
/// what the count of a changed period counts.
pub(crate) fn past_notifications(before: Timestamp) -> Condition {
    Condition::all().add(Expr::col(NotificationRow::At).lt(to_micros(before)))
}

/// The condition that a notification belongs to one batch of e-mail: the changes to an issue, the
/// news of a document (no issue, the document as its record), or the rest, about neither.
fn in_batch(batch: MailBatch) -> Condition {
    let no_issue = Expr::col(NotificationRow::Issue).is_null();
    match batch {
        MailBatch::Issue(issue) => {
            Condition::all().add(Expr::col(NotificationRow::Issue).eq(issue.stored()))
        }
        MailBatch::Document(document) => Condition::all()
            .add(no_issue)
            .add(Expr::col(NotificationRow::Record).eq(document.stored())),
        MailBatch::Other => {
            let mut documents = Query::select();
            documents.column(DocumentRow::Id).from(DocumentRow::Table);
            Condition::all().add(no_issue).add(
                Condition::any()
                    .add(Expr::col(NotificationRow::Record).is_null())
                    .add(Expr::col(NotificationRow::Record).not_in_subquery(documents)),
            )
        }
    }
}

impl NotificationStore for AuthStorage {
    async fn notification_events(&self, limit: u64) -> Result<Vec<(i64, DomainEvent)>, StoreError> {
        self.database().outbox_events(CONSUMER, limit).await
    }

    async fn store_notifications(
        &self,
        rows: &[Notification],
        jobs: &[QueuedJob],
        position: i64,
        now: Timestamp,
    ) -> Result<(), StoreError> {
        // The rows, the jobs and the place of the reader are one step: a reader that stops reads
        // the same events again, and the rows it made once are not made twice.
        let mut transaction = self.database().begin().await?;
        insert(&mut transaction, rows).await?;
        for queued in jobs {
            let job = NewJob {
                kind: queued.kind.clone(),
                payload: queued.payload.clone(),
                run_at: queued.run_at,
                max_attempts: JOB_ATTEMPTS_MAX,
            };
            enqueue(&mut transaction, queued.id, &job, now).await?;
        }
        outbox_move(&mut transaction, &consumer_name(CONSUMER)?, position, now).await?;
        transaction.commit().await
    }

    async fn notifications_of(
        &self,
        recipient: UserId,
        filter: NotificationFilter,
        before: Option<NotificationId>,
        limit: u64,
    ) -> Result<Vec<Notification>, StoreError> {
        // Newest first by when the event happened; the ID, the time the row was made, breaks a tie,
        // so rows of one moment keep one order (M5-F107) and a page goes on where the last ended.
        let mut select = select();
        select
            .and_where(Expr::col(NotificationRow::Recipient).eq(recipient.stored()))
            .and_where(Expr::col(NotificationRow::InApp).eq(true))
            .order_by(NotificationRow::At, Order::Desc)
            .order_by(NotificationRow::Id, Order::Desc)
            .limit(limit);
        match filter {
            NotificationFilter::All => {}
            NotificationFilter::Unread => {
                select.and_where(Expr::col(NotificationRow::ReadAt).is_null());
            }
            NotificationFilter::Mentions => {
                select.and_where(
                    Expr::col(NotificationRow::Kind).eq(NotificationKind::Mentioned.code()),
                );
            }
        }
        if let Some(before) = before {
            select.and_where(after_in_the_list(recipient, before));
        }
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_notification)
            .collect()
    }

    async fn waiting_mail(
        &self,
        recipient: UserId,
        batch: MailBatch,
        until: Timestamp,
        limit: u64,
    ) -> Result<Vec<Notification>, StoreError> {
        let mut select = select();
        select
            .and_where(Expr::col(NotificationRow::Recipient).eq(recipient.stored()))
            .and_where(Expr::col(NotificationRow::Mail).eq(MailState::Waiting.code()))
            .and_where(Expr::col(NotificationRow::At).lte(to_micros(until)))
            .order_by(NotificationRow::At, Order::Asc)
            .order_by(NotificationRow::Id, Order::Asc)
            .limit(limit);
        select.cond_where(in_batch(batch));
        self.database()
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_notification)
            .collect()
    }

    async fn set_mail_state(
        &self,
        ids: &[NotificationId],
        state: MailState,
    ) -> Result<(), StoreError> {
        if ids.is_empty() {
            return Ok(());
        }
        let mut update = Query::update();
        update
            .table(NotificationRow::Table)
            .value(NotificationRow::Mail, state.code())
            .and_where(Expr::col(NotificationRow::Id).is_in(ids_of(ids)));
        self.database().execute(&update).await?;
        Ok(())
    }

    async fn finish_mail(
        &self,
        recipient: UserId,
        batch: MailBatch,
        until: Timestamp,
        state: MailState,
    ) -> Result<u64, StoreError> {
        let mut update = Query::update();
        update
            .table(NotificationRow::Table)
            .value(NotificationRow::Mail, state.code())
            .and_where(Expr::col(NotificationRow::Recipient).eq(recipient.stored()))
            .and_where(Expr::col(NotificationRow::Mail).eq(MailState::Waiting.code()))
            .and_where(Expr::col(NotificationRow::At).lte(to_micros(until)));
        update.cond_where(in_batch(batch));
        self.database().execute(&update).await
    }

    async fn mail_password(&self) -> Result<Option<Zeroizing<Vec<u8>>>, StoreError> {
        match self
            .database()
            .get_secret(self.key_ring(), &password_name()?)
            .await
        {
            Ok(secret) => Ok(Some(secret)),
            Err(StoreError::Secret(SecretProblem::Missing)) => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn put_mail_password(&self, secret: &[u8], at: Timestamp) -> Result<(), StoreError> {
        self.database()
            .put_secret(self.key_ring(), &password_name()?, secret, at)
            .await
    }

    async fn forget_mail_password(transaction: &mut Transaction) -> Result<(), StoreError> {
        Database::delete_secret_in(transaction, &password_name()?)
            .await
            .map(|_| ())
    }

    async fn delete_mail_password(&self) -> Result<(), StoreError> {
        self.database()
            .delete_secret(&password_name()?)
            .await
            .map(|_| ())
    }

    async fn purge_notifications(&self, before: Timestamp, limit: u64) -> Result<u64, StoreError> {
        let delete = delete_limited(
            NotificationRow::Table,
            &[NotificationRow::Id],
            past_notifications(before),
            limit,
        );
        self.database().execute(&delete).await
    }

    async fn mark_notifications_read(
        transaction: &mut Transaction,
        recipient: UserId,
        ids: &[NotificationId],
        at: Timestamp,
    ) -> Result<u64, StoreError> {
        if ids.is_empty() {
            return Ok(0);
        }
        let mut update = Query::update();
        update
            .table(NotificationRow::Table)
            .value(NotificationRow::ReadAt, to_micros(at))
            .and_where(Expr::col(NotificationRow::Recipient).eq(recipient.stored()))
            .and_where(Expr::col(NotificationRow::Id).is_in(ids_of(ids)))
            .and_where(Expr::col(NotificationRow::ReadAt).is_null());
        transaction.execute(&update).await
    }

    async fn mark_notifications_read_up_to(
        transaction: &mut Transaction,
        recipient: UserId,
        up_to: NotificationId,
        at: Timestamp,
    ) -> Result<u64, StoreError> {
        let mut update = Query::update();
        update
            .table(NotificationRow::Table)
            .value(NotificationRow::ReadAt, to_micros(at))
            .and_where(Expr::col(NotificationRow::Recipient).eq(recipient.stored()))
            .and_where(Expr::col(NotificationRow::Id).lte(up_to.stored()))
            .and_where(Expr::col(NotificationRow::InApp).eq(true))
            .and_where(Expr::col(NotificationRow::ReadAt).is_null());
        transaction.execute(&update).await
    }
}

#[cfg(test)]
#[path = "tests/notifications.rs"]
pub(crate) mod tests;
