//! The adapter of the port of *Recently opened* (`bb_app::recently_opened::OpenedStore`): what each
//! person opened last (CFG-03). Opening a thing again changes its row, and a person never keeps more
//! than [`RECENTLY_OPENED_MOST`] rows: the oldest are deleted in the same change that adds one.

use bb_app::recently_opened::OpenedStore;
use bb_core::id::{EntityId, UserId};
use bb_core::recently_opened::{Opened, OpenedKind, RECENTLY_OPENED_MOST};
use jiff::Timestamp;
use sea_query::{Expr, ExprTrait as _, Order, Query};

use crate::auth::AuthStorage;
use crate::db::{Row, StoredId as _, Transaction, to_micros};
use crate::error::StoreError;
use crate::locks::{LockClass, lock_key};
use crate::schema::OpenedRow;

const COLUMNS: [OpenedRow; 4] = [
    OpenedRow::Person,
    OpenedRow::Kind,
    OpenedRow::Target,
    OpenedRow::OpenedAt,
];

fn read_opened(row: &Row) -> Result<Opened, StoreError> {
    Ok(Opened {
        person: row.id::<UserId>(OpenedRow::Person)?,
        kind: OpenedKind::from_code(&row.get::<String>(OpenedRow::Kind)?)
            .ok_or(StoreError::Corrupt("a kind of opened thing"))?,
        target: row.id::<EntityId>(OpenedRow::Target)?,
        opened_at: row.time(OpenedRow::OpenedAt)?,
    })
}

impl OpenedStore for AuthStorage {
    async fn opened_by_in(
        transaction: &mut Transaction,
        person: UserId,
    ) -> Result<Vec<Opened>, StoreError> {
        let mut select = Query::select();
        select
            .columns(COLUMNS)
            .from(OpenedRow::Table)
            .and_where(Expr::col(OpenedRow::Person).eq(person.stored()))
            .order_by(OpenedRow::OpenedAt, Order::Desc)
            .order_by(OpenedRow::Target, Order::Desc);
        transaction
            .fetch_all(&select)
            .await?
            .iter()
            .map(read_opened)
            .collect()
    }

    async fn lock_opened_of(
        transaction: &mut Transaction,
        person: UserId,
    ) -> Result<(), StoreError> {
        // The same class as the pins and the saved searches of a person: all are the person's own
        // lists and never change in one transaction.
        transaction
            .advisory_lock(LockClass::SavedSearches, lock_key(person.to_bytes()))
            .await
    }

    async fn put_opened(
        transaction: &mut Transaction,
        person: UserId,
        kind: OpenedKind,
        target: EntityId,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        let mut delete = Query::delete();
        delete
            .from_table(OpenedRow::Table)
            .and_where(Expr::col(OpenedRow::Person).eq(person.stored()))
            .and_where(Expr::col(OpenedRow::Kind).eq(kind.code()))
            .and_where(Expr::col(OpenedRow::Target).eq(target.stored()));
        transaction.execute(&delete).await?;
        let mut insert = Query::insert();
        insert
            .into_table(OpenedRow::Table)
            .columns(COLUMNS)
            .values([
                Expr::val(person.stored()),
                Expr::val(kind.code()),
                Expr::val(target.stored()),
                Expr::val(to_micros(at)),
            ])
            .map_err(|_| StoreError::Corrupt("an opened thing"))?;
        transaction.execute(&insert).await?;
        // The rows beyond the newest few go in the same change.
        let held = Self::opened_by_in(transaction, person).await?;
        for old in held.iter().skip(RECENTLY_OPENED_MOST) {
            let mut delete = Query::delete();
            delete
                .from_table(OpenedRow::Table)
                .and_where(Expr::col(OpenedRow::Person).eq(person.stored()))
                .and_where(Expr::col(OpenedRow::Kind).eq(old.kind.code()))
                .and_where(Expr::col(OpenedRow::Target).eq(old.target.stored()));
            transaction.execute(&delete).await?;
        }
        Ok(())
    }
}
