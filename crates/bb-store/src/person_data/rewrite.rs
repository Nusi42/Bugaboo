//! Rewriting the changes of the events, the history and the notifications (ADR-0044, decision 6;
//! ADR-0045, decision 4): the one way a value is taken out of a stored change. A removal scrubs the
//! changes about the person's records and the person's words; a deleted version of a document
//! takes what it held out of the changes about its document.

use bb_app::privacy::removal::{Scrub, ScrubbedTable};
use bb_core::event::FieldChange;
use sea_query::{Alias, Cond, Expr, ExprTrait as _, Iden, Order, Query, SelectStatement};

use crate::db::{Row, StoredId as _, Transaction};
use crate::error::StoreError;
use crate::schema::{Event, HistoryEntryRow, NotificationRow};
use crate::walk_index::{Indexed, KeyPart, after_key, name};

/// The columns of a table whose changes a removal scrubs: those of its index of the walk (the
/// table, the key, the changes), the column of its event and the column of its reason, if any.
pub(super) fn columns_of(table: ScrubbedTable) -> Scrubbed {
    let (of, event, reason) = match table {
        ScrubbedTable::Events => (Indexed::Event, name(&Event::Id), Some(name(&Event::Reason))),
        ScrubbedTable::History => (Indexed::History, name(&HistoryEntryRow::Event), None),
        ScrubbedTable::Notifications => {
            (Indexed::Notification, name(&NotificationRow::Event), None)
        }
    };
    Scrubbed {
        table: of.table(),
        changes: of.changes(),
        event,
        key: of.key(),
        reason,
    }
}

/// How many rows one page of the scrub of the records reads in its change: the rows about the
/// person's records, which the index of each table finds.
const SCRUB_PAGE: u64 = 500;

/// A table whose changes are scrubbed: its column of changes, the column of its event, the columns
/// of its key (IDs, 16 bytes each), and the column of the reason, if it has one.
pub(super) struct Scrubbed {
    pub(super) table: Alias,
    pub(super) changes: Alias,
    pub(super) event: Alias,
    pub(super) key: Vec<Alias>,
    pub(super) reason: Option<Alias>,
}

/// How the changes of a row are scrubbed.
#[derive(Clone, Copy)]
pub(super) enum Scrubbing<'s> {
    /// Every value goes: the change is about a record of the person.
    Every,
    /// The values that hold one of the person's words go.
    Holding(&'s Scrub),
    /// The values equal to one of `values` go, only in the members named `fields`: what a deleted
    /// version of a document held, in the members a version writes.
    Equal {
        fields: &'s [&'s str],
        values: &'s [serde_json::Value],
    },
}

impl Scrubbing<'_> {
    fn takes_text(self, text: &str) -> bool {
        match self {
            Self::Every => true,
            Self::Holding(scrub) => scrub.holds(text),
            Self::Equal { .. } => false,
        }
    }

    fn takes(self, field: &str, value: Option<&serde_json::Value>) -> bool {
        match self {
            Self::Every => value.is_some(),
            Self::Holding(scrub) => value.is_some_and(|value| scrub.holds_value(value)),
            Self::Equal { fields, values } => {
                fields.contains(&field) && value.is_some_and(|value| values.contains(value))
            }
        }
    }
}

/// The changes `stored` with the values `how` names taken out.
fn scrubbed(stored: &str, how: Scrubbing<'_>) -> Result<String, StoreError> {
    let corrupt = |_| StoreError::Corrupt("the changes of an event");
    let mut changes: Vec<FieldChange> = serde_json::from_str(stored).map_err(corrupt)?;
    for change in &mut changes {
        if how.takes(&change.field, change.before.as_ref()) {
            change.before = None;
        }
        if how.takes(&change.field, change.after.as_ref()) {
            change.after = None;
        }
    }
    serde_json::to_string(&changes).map_err(corrupt)
}

/// The names the steps of a scrub read the changes and the reason of a row by (the key is read by
/// [`KeyPart`]).
#[derive(Clone, Copy, Iden)]
enum Read {
    Changes,
    Reason,
}

/// A row of a scrubbed table, as a step reads it.
pub(super) struct ReadRow {
    pub(super) key: Vec<Vec<u8>>,
    pub(super) changes: String,
    pub(super) reason: Option<String>,
}

/// The select of the key, the changes and the reason of the rows of `table`.
pub(super) fn read_rows(table: &Scrubbed) -> SelectStatement {
    let mut select = Query::select();
    select.from(table.table.clone());
    KeyPart::select(&mut select, &table.key);
    select.expr_as(Expr::col(table.changes.clone()), Read::Changes);
    match &table.reason {
        Some(reason) => select.expr_as(Expr::col(reason.clone()), Read::Reason),
        None => select.expr_as(Expr::val(Option::<String>::None), Read::Reason),
    };
    for column in &table.key {
        select.order_by(column.clone(), Order::Asc);
    }
    select
}

pub(super) fn read_row(table: &Scrubbed, row: &Row) -> Result<ReadRow, StoreError> {
    Ok(ReadRow {
        key: KeyPart::read(row, table.key.len())?,
        changes: row.get(Read::Changes)?,
        reason: row.get(Read::Reason)?,
    })
}

/// The scrubbed changes and whether the reason goes, when the row changes; none when it does not.
pub(super) fn scrubbed_row(
    row: &ReadRow,
    how: Scrubbing<'_>,
) -> Result<Option<(String, bool)>, StoreError> {
    let new = scrubbed(&row.changes, how)?;
    let drop_reason = row
        .reason
        .as_deref()
        .is_some_and(|text| how.takes_text(text));
    Ok((new != row.changes || drop_reason).then_some((new, drop_reason)))
}

/// Writes the scrubbed changes of `row`, only while its changes are still those it was read with:
/// a removal of somebody else that scrubbed the row meanwhile is not undone. Whether it was
/// written.
pub(super) async fn write_scrubbed(
    transaction: &mut Transaction,
    table: &Scrubbed,
    row: &ReadRow,
    (new, drop_reason): (String, bool),
) -> Result<u64, StoreError> {
    let mut update = Query::update();
    update
        .table(table.table.clone())
        .value(table.changes.clone(), new)
        .and_where(Expr::col(table.changes.clone()).eq(row.changes.clone()));
    if let (true, Some(column)) = (drop_reason, &table.reason) {
        update.value(column.clone(), Option::<String>::None);
    }
    for (column, value) in table.key.iter().zip(&row.key) {
        update.and_where(Expr::col(column.clone()).eq(value.clone()));
    }
    transaction.execute(&update).await
}

/// Writes the scrubbed changes (and reason) of each row of `table` that matches `rows` (every row
/// for none), going through them by key a page at a time: each row is read once with its key and
/// updated by it.
pub(super) async fn rewrite(
    transaction: &mut Transaction,
    table: &Scrubbed,
    rows: Option<Cond>,
    how: Scrubbing<'_>,
) -> Result<u64, StoreError> {
    let mut rewritten = 0;
    let mut last: Option<Vec<Vec<u8>>> = None;
    loop {
        let mut select = read_rows(table);
        select.limit(SCRUB_PAGE);
        if let Some(rows) = &rows {
            select.cond_where(rows.clone());
        }
        if let Some(last) = &last {
            select.cond_where(after_key(&table.key, last));
        }
        let page = transaction.fetch_all(&select).await?;
        for found in &page {
            let row = read_row(table, found)?;
            if let Some(scrubbed) = scrubbed_row(&row, how)? {
                rewritten += write_scrubbed(transaction, table, &row, scrubbed).await?;
            }
            last = Some(row.key);
        }
        if (page.len() as u64) < SCRUB_PAGE {
            return Ok(rewritten);
        }
    }
}

/// Takes every value equal to one of `values` in a member named `fields` out of the changes of the
/// events about `record`, of the history and of the notifications made from them, in the change
/// that is open; how many rows changed. A version of a document deleted for good takes its text, file, file name and change
/// note out of the history of its document this way (ADR-0045, decision 4).
pub(crate) async fn forget_values_about(
    transaction: &mut Transaction,
    record: &bb_core::event::EntityRef,
    (fields, values): (&[&str], &[serde_json::Value]),
) -> Result<u64, StoreError> {
    if values.is_empty() {
        return Ok(0);
    }
    let mut about = Query::select();
    about
        .column(Event::Id)
        .from(Event::Table)
        .and_where(Expr::col(Event::EntityKind).eq(record.kind.as_str()))
        .and_where(Expr::col(Event::EntityId).eq(record.id.stored()));
    let mut changed = 0;
    for table in ScrubbedTable::ALL {
        let scrubbed = columns_of(*table);
        changed += rewrite(
            transaction,
            &scrubbed,
            Some(Cond::all().add(Expr::col(scrubbed.event.clone()).in_subquery(about.clone()))),
            Scrubbing::Equal { fields, values },
        )
        .await?;
    }
    Ok(changed)
}
