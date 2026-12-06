//! Migration 80: the links between documents and issues, who follows a document, and the
//! ready-made pages of the organization (DOC-04, DOC-06, ISS-07, ADR-0051, decisions 8, 9 and 12).
//!
//! A link names its document and its issue, and goes with either when it is deleted for good; a
//! document and an issue have at most one link of each kind. A link by hand keeps the person who
//! made it, with no reference (PRIV-04), and an index for the walk of a person's data (ADR-0044).
//! A follow goes with its document. The ready-made pages are the organization's own; the four it
//! starts with are copied in by the program once, at the next start, and the one row of
//! `ready_made_pages_made` says that they were, so a page an administrator removed stays removed:
//! the copy looks for that row under the lock of the settings, so a second server finds it and
//! copies nothing. A name is used once. A notification
//! names the document its news is about, which gathers its e-mail.
//! The pages are not written here: the migration stays what it was when their words change.

use sea_query::{ColumnDef, ForeignKey, ForeignKeyAction, Index, Table};

use super::{Step, id_column};
use crate::schema::{
    DocumentFollowRow, DocumentIssueLinkRow, DocumentRow, IssueRow, NotificationRow,
    ReadyMadePageRow, ReadyMadePagesMadeRow,
};

/// A moment, in microseconds.
fn moment(column: impl sea_query::Iden + 'static) -> ColumnDef {
    ColumnDef::new(column).big_integer().not_null().to_owned()
}

/// An index of `table` on `columns`, named `name`.
fn index<T>(name: &str, table: T, columns: &[T], unique: bool) -> Step
where
    T: sea_query::Iden + Copy + 'static,
{
    let mut index = Index::create();
    index.name(name).table(table);
    for column in columns {
        index.col(*column);
    }
    if unique {
        index.unique();
    }
    Step::Index(index)
}

fn links() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(DocumentIssueLinkRow::Table)
                .col(id_column(DocumentIssueLinkRow::Document))
                .col(id_column(DocumentIssueLinkRow::Issue))
                .col(ColumnDef::new(DocumentIssueLinkRow::Kind).text().not_null())
                .col(ColumnDef::new(DocumentIssueLinkRow::MadeBy).blob())
                .col(moment(DocumentIssueLinkRow::MadeAt))
                .foreign_key(
                    ForeignKey::create()
                        .from(DocumentIssueLinkRow::Table, DocumentIssueLinkRow::Document)
                        .to(DocumentRow::Table, DocumentRow::Id)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(DocumentIssueLinkRow::Table, DocumentIssueLinkRow::Issue)
                        .to(IssueRow::Table, IssueRow::Id)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .to_owned(),
        ),
        index(
            "document_issue_link_by_document",
            DocumentIssueLinkRow::Table,
            &[
                DocumentIssueLinkRow::Document,
                DocumentIssueLinkRow::Issue,
                DocumentIssueLinkRow::Kind,
            ],
            true,
        ),
        // The *Documents* of an issue.
        index(
            "document_issue_link_by_issue",
            DocumentIssueLinkRow::Table,
            &[DocumentIssueLinkRow::Issue],
            false,
        ),
        index(
            "document_issue_link_by_maker",
            DocumentIssueLinkRow::Table,
            &[DocumentIssueLinkRow::MadeBy],
            false,
        ),
    ]
}

fn follows() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(DocumentFollowRow::Table)
                .col(id_column(DocumentFollowRow::Document))
                .col(id_column(DocumentFollowRow::Person))
                .col(moment(DocumentFollowRow::Since))
                .foreign_key(
                    ForeignKey::create()
                        .from(DocumentFollowRow::Table, DocumentFollowRow::Document)
                        .to(DocumentRow::Table, DocumentRow::Id)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .to_owned(),
        ),
        index(
            "document_follow_by_document",
            DocumentFollowRow::Table,
            &[DocumentFollowRow::Document, DocumentFollowRow::Person],
            true,
        ),
        index(
            "document_follow_by_person",
            DocumentFollowRow::Table,
            &[DocumentFollowRow::Person],
            false,
        ),
    ]
}

fn ready_made_pages() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(ReadyMadePageRow::Table)
                .col(id_column(ReadyMadePageRow::Id).primary_key())
                .col(ColumnDef::new(ReadyMadePageRow::Name).text().not_null())
                .col(ColumnDef::new(ReadyMadePageRow::Text).text().not_null())
                .col(
                    ColumnDef::new(ReadyMadePageRow::Position)
                        .big_integer()
                        .not_null(),
                )
                .col(ColumnDef::new(ReadyMadePageRow::MadeBy).blob())
                .col(moment(ReadyMadePageRow::MadeAt))
                .col(ColumnDef::new(ReadyMadePageRow::ChangedBy).blob())
                .col(moment(ReadyMadePageRow::ChangedAt))
                .col(
                    ColumnDef::new(ReadyMadePageRow::Version)
                        .big_integer()
                        .not_null(),
                )
                .to_owned(),
        ),
        index(
            "ready_made_page_by_maker",
            ReadyMadePageRow::Table,
            &[ReadyMadePageRow::MadeBy],
            false,
        ),
        index(
            "ready_made_page_by_changer",
            ReadyMadePageRow::Table,
            &[ReadyMadePageRow::ChangedBy],
            false,
        ),
        // A name is used once among the ready-made pages.
        index(
            "ready_made_page_by_name",
            ReadyMadePageRow::Table,
            &[ReadyMadePageRow::Name],
            true,
        ),
        Step::Table(
            Table::create()
                .table(ReadyMadePagesMadeRow::Table)
                .col(
                    ColumnDef::new(ReadyMadePagesMadeRow::Key)
                        .big_integer()
                        .not_null()
                        .primary_key(),
                )
                .col(moment(ReadyMadePagesMadeRow::MadeAt))
                .to_owned(),
        ),
    ]
}

/// The document a notification is about: it names the batch of the e-mail of the news of a
/// document, also after the document is deleted for good, so it refers to nothing.
fn notification_document() -> Step {
    Step::Alter(
        Table::alter()
            .table(NotificationRow::Table)
            .add_column(ColumnDef::new(NotificationRow::Document).blob())
            .to_owned(),
    )
}

pub(super) fn steps() -> Vec<Step> {
    let mut steps = links();
    steps.extend(follows());
    steps.extend(ready_made_pages());
    steps.push(notification_document());
    steps
}

#[cfg(test)]
mod tests {
    use bb_app::documents::DocumentLinkStore as _;
    use bb_testing::{TestResult, each_database};

    use super::super::{Database, latest_version};
    use crate::anchor::LogSeal;
    use crate::auth::AuthStorage;
    use crate::test_support::at;

    /// The number of this migration.
    const VERSION: i64 = 80;

    #[tokio::test]
    async fn doc_06_migration_80_leaves_the_ready_made_pages_to_the_next_start() -> TestResult {
        each_database("migration_80_document_links", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(VERSION - 3, at(0)).await?;
            let ran = database.migrate(at(1)).await?;
            assert!(ran.contains(&VERSION));
            assert!(latest_version() >= VERSION);
            let folder = tempfile::tempdir()?;
            let keys = std::sync::Arc::new(database.open_keys(&folder.path().join("keys")).await?);
            let seal = LogSeal::new(&keys, folder.path().join("head.log"));
            let storage = AuthStorage::new(database, keys, seal);
            // The tables are there and empty: the program copies the pages in at its next start.
            assert!(!storage.ready_made_pages_made().await?);
            assert_eq!(storage.ready_made_pages().await?, Vec::new());
            Ok(())
        })
        .await
    }
}
