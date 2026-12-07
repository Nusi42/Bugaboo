//! The records of the trash besides issues and their files (ADR-0045, amendments 2026-11-24 and
//! 2026-12-04): saved searches, dashboards, releases, and the folders and documents of the trash of
//! documents go for good after the period of their trash, each with the rows
//! that are its parts and the events about it, in one change for each kind. [`TrashedKind`] is the
//! one list of these kinds with their tables and parts; the purge and the count of a changed period
//! both read it, so they cannot drift apart.
//!
//! A release that an issue still names stays, also when the issue is in the trash: the issue goes
//! first (the purge of issues runs before), and the release goes with a later purge.

use std::collections::BTreeMap;

use bb_core::event::RecordKind;
use bb_core::id::ProjectId;
use jiff::Timestamp;
use sea_query::{
    Alias, ColumnRef, Cond, Condition, Expr, ExprTrait as _, IntoColumnRef as _, IntoTableRef as _,
    Query, SelectStatement, SimpleExpr, TableRef, UnionType,
};

use super::{delete_events, events_about, hold_trashed, trashed_before};
use crate::db::{Database, StoredId as _, Transaction, to_micros};
use crate::error::StoreError;
use crate::locks::LockClass;
use crate::schema::{
    DashboardBoxRow, DashboardRow, DashboardShareRow, DocumentFollowRow, DocumentIssueLinkRow,
    DocumentRow, DocumentVersionRow, FileLockRow, FolderRow, IssueFoundInRow, IssueRow,
    NotificationRow, OpenedRow, PinRow, ProjectDefaultListRow, ReleaseRow, SavedSearchRow,
    SearchCardLimitRow, SearchColumnRow, SearchMailRow, SearchShareRow, TextIndexRow, TextMarkRow,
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
            // The restriction of a document or a folder (`document_restriction` and
            // `document_restriction_group`, migration 79) goes with it by the cascade of its
            // foreign key, so it is not listed here.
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
                // A pin to a document goes with it when it is deleted for good (ADR-0050, decision 12);
                // until then it is left out of what the person sees while the document is in the trash.
                part(
                    PinRow::Table.into_table_ref(),
                    PinRow::Target.into_column_ref(),
                ),
                part(
                    OpenedRow::Table.into_table_ref(),
                    OpenedRow::Target.into_column_ref(),
                ),
            ],
            Self::Folder => vec![
                part(
                    TextIndexRow::Table.into_table_ref(),
                    TextIndexRow::Folder.into_column_ref(),
                ),
                part(
                    PinRow::Table.into_table_ref(),
                    PinRow::Target.into_column_ref(),
                ),
                part(
                    OpenedRow::Table.into_table_ref(),
                    OpenedRow::Target.into_column_ref(),
                ),
            ],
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

    /// What keeps a record of this kind in the trash after its period (ADR-0045, amendment
    /// 2026-12-04), and for the trash of documents what limits a step to the projects of
    /// `projects`: a document of such a project with a version saved at or after the cutoff named
    /// with it (the keep period of the project's documents), and a folder while a document or a
    /// folder is still in it. Nothing keeps the other kinds. The caller names a bounded number of
    /// projects for each step, so the bound values of one statement stay within the limits of both
    /// databases; the projects of one cutoff share one branch.
    fn kept_by(self, projects: &[(ProjectId, Option<Timestamp>)]) -> Condition {
        let named = |column: ColumnRef| {
            Expr::col(column).is_in(projects.iter().map(|(project, _)| project.stored()))
        };
        match self {
            Self::Document => {
                let mut by_cutoff: BTreeMap<Timestamp, Vec<ProjectId>> = BTreeMap::new();
                for (project, cutoff) in projects {
                    if let Some(cutoff) = cutoff {
                        by_cutoff.entry(*cutoff).or_default().push(*project);
                    }
                }
                let mut inside = Cond::any();
                for (cutoff, kept) in &by_cutoff {
                    inside = inside.add(
                        Cond::all()
                            .add(
                                Expr::col((DocumentRow::Table, DocumentRow::Project))
                                    .is_in(kept.iter().map(|project| project.stored())),
                            )
                            .add(has_version_since(*cutoff)),
                    );
                }
                let mut condition = Cond::all().add(named(
                    (DocumentRow::Table, DocumentRow::Project).into_column_ref(),
                ));
                if !by_cutoff.is_empty() {
                    condition = condition.add(inside.not());
                }
                condition
            }
            // A folder goes after everything in it: a document kept in it, or a folder below it,
            // keeps it, so no kept record points to a folder that is gone. The purge takes the
            // folders of a tree from the bottom up, a round of one change each.
            Self::Folder => {
                let mut documents = Query::select();
                documents
                    .expr(Expr::val(1))
                    .from(DocumentRow::Table)
                    .and_where(
                        Expr::col((DocumentRow::Table, DocumentRow::Folder))
                            .equals((FolderRow::Table, FolderRow::Id)),
                    );
                let below = Alias::new("below");
                let mut folders = Query::select();
                folders
                    .expr(Expr::val(1))
                    .from_as(FolderRow::Table, below.clone())
                    .and_where(
                        Expr::col((below, FolderRow::Parent))
                            .equals((FolderRow::Table, FolderRow::Id)),
                    );
                Cond::all()
                    .add(named(
                        (FolderRow::Table, FolderRow::Project).into_column_ref(),
                    ))
                    .add(Expr::exists(documents).not())
                    .add(Expr::exists(folders).not())
            }
            Self::SavedSearch | Self::Dashboard | Self::Release => Cond::all(),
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
        (before, projects): (Timestamp, &[(ProjectId, Option<Timestamp>)]),
        limit: u64,
    ) -> Result<Vec<Vec<u8>>, StoreError> {
        let also = self.may_go().add(self.kept_by(projects));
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
/// kind, each kind in one change with the parts and the events of its records; for the trash of
/// documents only of the projects of `projects`, leaving what their keep periods keep
/// (`TrashedKind::kept_by`). Says how many went.
pub(crate) async fn purge(
    database: &Database,
    kinds: &[TrashedKind],
    (before, projects): (Timestamp, &[(ProjectId, Option<Timestamp>)]),
    limit: u64,
) -> Result<u64, StoreError> {
    let mut gone = 0_u64;
    for kind in kinds.iter().copied() {
        // The folders of a tree go from the bottom up: a round takes the folders nothing is in
        // any more, until a round takes none.
        loop {
            let left = limit.saturating_sub(gone);
            if left == 0 {
                return Ok(gone);
            }
            let mut transaction = database.begin().await?;
            let records = kind
                .hold(&mut transaction, (before, projects), left)
                .await?;
            if records.is_empty() {
                break;
            }
            delete_with_parts(&mut transaction, kind, &records).await?;
            transaction.commit().await?;
            gone = gone.saturating_add(u64::try_from(records.len()).unwrap_or(u64::MAX));
            if kind != TrashedKind::Folder {
                break;
            }
        }
    }
    Ok(gone)
}

/// The projects with a folder or a document that went into the trash before `before`: those the
/// purge of the trash of documents looks at.
pub(crate) async fn trashed_document_projects(
    database: &Database,
    before: Timestamp,
) -> Result<Vec<ProjectId>, StoreError> {
    let mut folders = Query::select();
    folders
        .column(FolderRow::Project)
        .from(FolderRow::Table)
        .and_where(Expr::col(FolderRow::DeletedAt).lt(to_micros(before)));
    let mut select = Query::select();
    select
        .distinct()
        .column(DocumentRow::Project)
        .from(DocumentRow::Table)
        .and_where(Expr::col(DocumentRow::DeletedAt).lt(to_micros(before)))
        .union(UnionType::Distinct, folders);
    database
        .fetch_all(&select)
        .await?
        .iter()
        .map(|row| row.id(DocumentRow::Project))
        .collect()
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
    if matches!(kind, TrashedKind::Document | TrashedKind::Folder) {
        // The rows of the text index are written one writer at a time (`LockClass::TextIndex`):
        // their deletion waits for a writer that reads them, so none comes back.
        transaction.advisory_lock(LockClass::TextIndex, 0).await?;
    }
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
        // The mark of how a page was written with AI names the page by its ID and kind, not by a
        // foreign key, so it goes here with its page (COMP-09).
        let mut marks = Query::delete();
        marks
            .from_table(TextMarkRow::Table)
            .and_where(Expr::col(TextMarkRow::EntityKind).eq(RecordKind::Document.code()))
            .and_where(Expr::col(TextMarkRow::EntityId).is_in(records.to_vec()));
        transaction.execute(&marks).await?;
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

/// That the document of the row being read has a version saved at or after `cutoff`: inside the
/// keep period of its project. The one condition of the purge of the trash and of *Delete them*.
pub(crate) fn has_version_since(cutoff: Timestamp) -> SimpleExpr {
    let mut young = Query::select();
    young
        .expr(Expr::val(1))
        .from(DocumentVersionRow::Table)
        .and_where(
            Expr::col((DocumentVersionRow::Table, DocumentVersionRow::Document))
                .equals((DocumentRow::Table, DocumentRow::Id)),
        )
        .and_where(
            Expr::col((DocumentVersionRow::Table, DocumentVersionRow::SavedAt))
                .gte(to_micros(cutoff)),
        );
    Expr::exists(young)
}

#[cfg(test)]
#[path = "../tests/trash_records.rs"]
mod tests;
