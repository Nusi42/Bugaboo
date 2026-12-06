//! The records of the trash besides issues and their files (ADR-0045, amendments 2026-11-24 and
//! 2026-12-04): saved searches, dashboards, releases, and the folders and documents of the trash of
//! documents go for good after the period of their trash, each with the rows
//! that are its parts and the events about it, in one change for each kind. [`TrashedKind`] is the
//! one list of these kinds with their tables and parts; the purge and the count of a changed period
//! both read it, so they cannot drift apart.
//!
//! A release that an issue still names stays, also when the issue is in the trash: the issue goes
//! first (the purge of issues runs before), and the release goes with a later purge.

use bb_core::event::RecordKind;
use jiff::Timestamp;
use sea_query::{
    ColumnRef, Cond, Condition, Expr, ExprTrait as _, IntoColumnRef as _, IntoTableRef as _, Query,
    SelectStatement, TableRef,
};

use super::{delete_events, events_about, hold_trashed, trashed_before};
use crate::db::{Database, Transaction};
use crate::error::StoreError;
use crate::schema::{
    DashboardBoxRow, DashboardRow, DashboardShareRow, DocumentFollowRow, DocumentIssueLinkRow,
    DocumentRow, DocumentVersionRow, FileLockRow, FolderRow, IssueFoundInRow, IssueRow,
    NotificationRow, ProjectDefaultListRow, ReleaseRow, SavedSearchRow, SearchCardLimitRow,
    SearchColumnRow, SearchMailRow, SearchShareRow, TextIndexRow,
};

/// A kind of record that has a trash, besides issues and their files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrashedKind {
    SavedSearch,
    Dashboard,
    Release,
    /// A page or a file of the documents, with its versions (ADR-0051, decision 11).
    Document,
    /// A folder of the documents, after the documents in it.
    Folder,
}

impl TrashedKind {
    /// The kinds of the trash (`KeepKind::Trash`), in the order the purge takes them.
    pub(crate) const ALL: [Self; 3] = [Self::SavedSearch, Self::Dashboard, Self::Release];

    /// The kinds of the trash of documents (`KeepKind::DocumentTrash`), in the order the purge takes
    /// them: the documents before the folders they were in.
    pub(crate) const OF_DOCUMENTS: [Self; 2] = [Self::Document, Self::Folder];

    /// The table of the records, and the column of their IDs.
    fn table(self) -> (TableRef, ColumnRef) {
        match self {
            Self::SavedSearch => (
                SavedSearchRow::Table.into_table_ref(),
                (SavedSearchRow::Table, SavedSearchRow::Id).into_column_ref(),
            ),
            Self::Dashboard => (
                DashboardRow::Table.into_table_ref(),
                (DashboardRow::Table, DashboardRow::Id).into_column_ref(),
            ),
            Self::Release => (
                ReleaseRow::Table.into_table_ref(),
                (ReleaseRow::Table, ReleaseRow::Id).into_column_ref(),
            ),
            Self::Document => (
                DocumentRow::Table.into_table_ref(),
                (DocumentRow::Table, DocumentRow::Id).into_column_ref(),
            ),
            Self::Folder => (
                FolderRow::Table.into_table_ref(),
                (FolderRow::Table, FolderRow::Id).into_column_ref(),
            ),
        }
    }

    /// What the events about such a record are about.
    const fn record(self) -> RecordKind {
        match self {
            Self::SavedSearch => RecordKind::SavedSearch,
            Self::Dashboard => RecordKind::Dashboard,
            Self::Release => RecordKind::Release,
            Self::Document => RecordKind::Document,
            Self::Folder => RecordKind::DocumentFolder,
        }
    }

    /// The rows that name such a record and go with it: its parts, and what was made for it (the
    /// e-mailed searches of a saved search, the list of a project). A pin went when its target went
    /// into the trash; a box of another dashboard that reads a saved search names it without a
    /// reference and is left out once the search is gone (ADR-0050).
    fn parts(self) -> Vec<(TableRef, ColumnRef)> {
        let part = |table: TableRef, column: ColumnRef| (table, column);
        match self {
            Self::SavedSearch => vec![
                part(
                    SearchColumnRow::Table.into_table_ref(),
                    SearchColumnRow::Search.into_column_ref(),
                ),
                part(
                    SearchCardLimitRow::Table.into_table_ref(),
                    SearchCardLimitRow::Search.into_column_ref(),
                ),
                part(
                    SearchShareRow::Table.into_table_ref(),
                    SearchShareRow::Search.into_column_ref(),
                ),
                part(
                    SearchMailRow::Table.into_table_ref(),
                    SearchMailRow::Search.into_column_ref(),
                ),
                part(
                    ProjectDefaultListRow::Table.into_table_ref(),
                    ProjectDefaultListRow::Search.into_column_ref(),
                ),
            ],
            Self::Dashboard => vec![
                part(
                    DashboardBoxRow::Table.into_table_ref(),
                    DashboardBoxRow::Dashboard.into_column_ref(),
                ),
                part(
                    DashboardShareRow::Table.into_table_ref(),
                    DashboardShareRow::Dashboard.into_column_ref(),
                ),
            ],
            // The rows of the text index go with their document (DOC-05); the reader of the
            // outbox took them out when it went into the trash, unless it has not come so far yet.
            Self::Document => vec![
                part(
                    DocumentVersionRow::Table.into_table_ref(),
                    DocumentVersionRow::Document.into_column_ref(),
                ),
                part(
                    DocumentIssueLinkRow::Table.into_table_ref(),
                    DocumentIssueLinkRow::Document.into_column_ref(),
                ),
                part(
                    DocumentFollowRow::Table.into_table_ref(),
                    DocumentFollowRow::Document.into_column_ref(),
                ),
                part(
                    TextIndexRow::Table.into_table_ref(),
                    TextIndexRow::Document.into_column_ref(),
                ),
                part(
                    FileLockRow::Table.into_table_ref(),
                    FileLockRow::Document.into_column_ref(),
                ),
                part(
                    NotificationRow::Table.into_table_ref(),
                    NotificationRow::Record.into_column_ref(),
                ),
            ],
            Self::Folder => vec![part(
                TextIndexRow::Table.into_table_ref(),
                TextIndexRow::Folder.into_column_ref(),
            )],
            Self::Release => Vec::new(),
        }
    }

    /// What such a record of the trash needs besides its age to go: a release that no issue names.
    fn may_go(self) -> Condition {
        match self {
            Self::SavedSearch | Self::Dashboard | Self::Document | Self::Folder => Cond::all(),
            Self::Release => {
                let mut found_in = Query::select();
                found_in
                    .expr(Expr::val(1))
                    .from(IssueFoundInRow::Table)
                    .and_where(
                        Expr::col((IssueFoundInRow::Table, IssueFoundInRow::Release))
                            .equals((ReleaseRow::Table, ReleaseRow::Id)),
                    );
                let mut planned = Query::select();
                planned.expr(Expr::val(1)).from(IssueRow::Table).and_where(
                    Expr::col((IssueRow::Table, IssueRow::PlannedForRelease))
                        .equals((ReleaseRow::Table, ReleaseRow::Id)),
                );
                Cond::all()
                    .add(Expr::exists(found_in).not())
                    .add(Expr::exists(planned).not())
            }
        }
    }

    /// The records of this kind that went into the trash before `before` and may go: what the
    /// purge deletes, and what the count of a changed period counts.
    pub(crate) fn past(self, before: Timestamp) -> (TableRef, Condition) {
        let condition = match self {
            Self::SavedSearch => trashed_before(SavedSearchRow::DeletedAt, before),
            Self::Dashboard => trashed_before(DashboardRow::DeletedAt, before),
            Self::Release => trashed_before(ReleaseRow::DeletedAt, before),
            Self::Document => trashed_before(DocumentRow::DeletedAt, before),
            Self::Folder => trashed_before(FolderRow::DeletedAt, before),
        };
        (self.table().0, condition.add(self.may_go()))
    }

    /// Chooses at most `limit` records of this kind to purge and holds them for the change.
    async fn hold(
        self,
        transaction: &mut Transaction,
        before: Timestamp,
        limit: u64,
    ) -> Result<Vec<Vec<u8>>, StoreError> {
        let also = self.may_go();
        match self {
            Self::SavedSearch => {
                hold_trashed(
                    transaction,
                    SavedSearchRow::Table,
                    (SavedSearchRow::Id, SavedSearchRow::DeletedAt),
                    also,
                    before,
                    limit,
                )
                .await
            }
            Self::Dashboard => {
                hold_trashed(
                    transaction,
                    DashboardRow::Table,
                    (DashboardRow::Id, DashboardRow::DeletedAt),
                    also,
                    before,
                    limit,
                )
                .await
            }
            Self::Release => {
                hold_trashed(
                    transaction,
                    ReleaseRow::Table,
                    (ReleaseRow::Id, ReleaseRow::DeletedAt),
                    also,
                    before,
                    limit,
                )
                .await
            }
            Self::Document => {
                hold_trashed(
                    transaction,
                    DocumentRow::Table,
                    (DocumentRow::Id, DocumentRow::DeletedAt),
                    also,
                    before,
                    limit,
                )
                .await
            }
            Self::Folder => {
                hold_trashed(
                    transaction,
                    FolderRow::Table,
                    (FolderRow::Id, FolderRow::DeletedAt),
                    also,
                    before,
                    limit,
                )
                .await
            }
        }
    }
}

/// Deletes at most `limit` records of `kinds` that went into the trash before `before`, kind after
/// kind, each kind in one change with the parts and the events of its records; says how many went.
pub(crate) async fn purge(
    database: &Database,
    kinds: &[TrashedKind],
    before: Timestamp,
    limit: u64,
) -> Result<u64, StoreError> {
    let mut gone = 0_u64;
    for kind in kinds.iter().copied() {
        let left = limit.saturating_sub(gone);
        if left == 0 {
            break;
        }
        let mut transaction = database.begin().await?;
        let records = kind.hold(&mut transaction, before, left).await?;
        if records.is_empty() {
            continue;
        }
        delete_with_parts(&mut transaction, kind, &records).await?;
        transaction.commit().await?;
        gone = gone.saturating_add(u64::try_from(records.len()).unwrap_or(u64::MAX));
    }
    Ok(gone)
}

/// Deletes `records` of `kind` in the change that is open, with what goes with them: the events
/// about them, their parts (`TrashedKind::parts`), and for documents the traces of their
/// versions. The one way a record of these kinds goes for good, for the purge of the trash and
/// for *Delete them*.
pub(crate) async fn delete_with_parts(
    transaction: &mut Transaction,
    kind: TrashedKind,
    records: &[Vec<u8>],
) -> Result<(), StoreError> {
    let (table, id) = kind.table();
    let mut chosen = Query::select();
    chosen
        .column(id.clone())
        .from(table.clone())
        .and_where(Expr::col(id.clone()).is_in(records.to_vec()));
    if kind == TrashedKind::Document {
        let mut versions = Query::select();
        versions
            .column(DocumentVersionRow::Id)
            .from(DocumentVersionRow::Table)
            .and_where(Expr::col(DocumentVersionRow::Document).is_in(records.to_vec()));
        delete_version_traces(transaction, &versions).await?;
    }
    delete_events(transaction, &events_about(kind.record(), chosen)).await?;
    for (part, column) in kind.parts().into_iter().chain([(table, id)]) {
        let mut delete = Query::delete();
        delete
            .from_table(part)
            .and_where(Expr::col(column).is_in(records.to_vec()));
        transaction.execute(&delete).await?;
    }
    Ok(())
}

/// Deletes what tells of the versions `versions` finds, before they go: the events of the virus
/// check of their files and the notifications about them (a file held back).
pub(crate) async fn delete_version_traces(
    transaction: &mut Transaction,
    versions: &SelectStatement,
) -> Result<(), StoreError> {
    let mut notifications = Query::delete();
    notifications
        .from_table(NotificationRow::Table)
        .and_where(Expr::col(NotificationRow::Record).in_subquery(versions.clone()));
    transaction.execute(&notifications).await?;
    delete_events(
        transaction,
        &events_about(RecordKind::FileCheck, versions.clone()),
    )
    .await
}

#[cfg(test)]
#[path = "../tests/trash_records.rs"]
mod tests;
