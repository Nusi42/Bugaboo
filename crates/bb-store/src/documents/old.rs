//! The documents of a project past the keep period of its documents (ADR-0045, amendment
//! 2026-12-04): a document is past it when no version of it was saved at or after the cutoff
//! (`has_version_since`, the condition the purge of the trash uses) and it was not changed since.
//! *Delete them* counts them by the person who made them, holds what a step deletes so a document
//! changed meanwhile stays (`choose_held`), and deletes them with what goes with a document
//! (`delete_with_parts`); their stored files go with the clean-up of files nothing points to. Both
//! read only what the administrator sees of the project's documents, by the one condition of
//! sight (`document_sight_condition`).

use bb_app::keeping::OldCount;
use bb_core::document_restriction::DocumentSight;
use bb_core::id::UserId;
use jiff::Timestamp;
use sea_query::{Cond, Expr, ExprTrait as _, Order, Query, SelectStatement};

use crate::db::{Reader, StoredId as _, Transaction, to_micros};
use crate::document_sight::document_sight_condition;
use crate::error::StoreError;
use crate::keeping::old_records::choose_held;
use crate::keeping::trash_records::{TrashedKind, delete_with_parts, has_version_since};
use crate::schema::{Computed, DocumentRow};

/// That a document was last changed before `before`: every new version changes it, so a document
/// changed since is never past the period, and the hold of *Delete them* asks it again of each row.
fn unchanged_since(before: Timestamp) -> Cond {
    Cond::all().add(Expr::col((DocumentRow::Table, DocumentRow::ChangedAt)).lt(to_micros(before)))
}

/// The documents of the project of `sight` that its reader sees whose newest version was saved
/// before `before`, of `person` when one is given.
fn past(sight: &DocumentSight, before: Timestamp, person: Option<UserId>) -> SelectStatement {
    let mut condition = Cond::all()
        .add(document_sight_condition(std::slice::from_ref(sight)))
        .add(unchanged_since(before))
        .add(has_version_since(before).not());
    if let Some(person) = person {
        condition =
            condition.add(Expr::col((DocumentRow::Table, DocumentRow::MadeBy)).eq(person.stored()));
    }
    let mut select = Query::select();
    select.from(DocumentRow::Table).cond_where(condition);
    select
}

pub(super) async fn count(
    reader: &mut impl Reader,
    sight: &DocumentSight,
    before: Timestamp,
) -> Result<Vec<OldCount>, StoreError> {
    let mut select = past(sight, before, None);
    select
        .column((DocumentRow::Table, DocumentRow::MadeBy))
        .expr_as(
            Expr::col((DocumentRow::Table, DocumentRow::Id)).count(),
            Computed::Total,
        )
        .group_by_col((DocumentRow::Table, DocumentRow::MadeBy))
        .order_by((DocumentRow::Table, DocumentRow::MadeBy), Order::Asc);
    reader
        .fetch_all(&select)
        .await?
        .iter()
        .map(|row| {
            let total: i64 = row.get(Computed::Total)?;
            Ok(OldCount {
                person: row.id(DocumentRow::MadeBy)?,
                count: u64::try_from(total).map_err(|_| StoreError::Corrupt("a count"))?,
            })
        })
        .collect()
}

pub(super) async fn delete(
    transaction: &mut Transaction,
    sight: &DocumentSight,
    before: Timestamp,
    person: Option<UserId>,
    limit: u64,
) -> Result<Vec<OldCount>, StoreError> {
    let (keys, counted) = choose_held(
        transaction,
        (DocumentRow::Table, past(sight, before, person)),
        (DocumentRow::Id, DocumentRow::MadeBy),
        (unchanged_since(before), DocumentRow::ChangedAt),
        limit,
    )
    .await?;
    if !keys.is_empty() {
        delete_with_parts(transaction, TrashedKind::Document, &keys).await?;
    }
    Ok(counted)
}
