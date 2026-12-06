//! Migration 82: the locks for editing of files and the numbers of the versions of documents
//! (DOC-02, DOC-07, ADR-0051, decisions 4 and 10).
//!
//! A file lock is a row of its own, at most one for each file (its document is the key): who holds
//! it and since when. The holder is kept with no reference (PRIV-04) and has an index, which the walk
//! of a person's data and the removal ask (ADR-0044); the moment has one, which the daily job that
//! ends the locks after their days asks.
//!
//! Each version of a document gets its number among the versions of its document, counted from 1
//! in the order they were made and never given twice, so *Restored from version 5* and the number
//! the security log names stay true after a version is deleted. The versions stored before get
//! their numbers in their order; the numbers are unique for each document. The keep period of
//! documents is a setting and needs no table.

use sea_query::{ColumnDef, ForeignKey, Index, Table};

use super::{Step, id_column};
use crate::db::FixedSql;
use crate::schema::{DocumentRow, DocumentVersionRow, FileLockRow};

/// The numbers of the versions stored before: each one's place in the order of its document.
const NUMBERS: &str = r#"UPDATE "document_version" SET "number" = (SELECT COUNT(*) FROM "document_version" AS "older" WHERE "older"."document" = "document_version"."document" AND "older"."record_version" <= "document_version"."record_version")"#;

fn numbers() -> Vec<Step> {
    vec![
        Step::Alter(
            Table::alter()
                .table(DocumentVersionRow::Table)
                .add_column(
                    ColumnDef::new(DocumentVersionRow::Number)
                        .big_integer()
                        .not_null()
                        .default(0),
                )
                .to_owned(),
        ),
        Step::Sql(FixedSql {
            sqlite: vec![NUMBERS],
            postgres: vec![NUMBERS],
        }),
        Step::Index(
            Index::create()
                .name("document_version_by_number")
                .table(DocumentVersionRow::Table)
                .col(DocumentVersionRow::Document)
                .col(DocumentVersionRow::Number)
                .unique()
                .to_owned(),
        ),
    ]
}

fn file_locks() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(FileLockRow::Table)
                .col(id_column(FileLockRow::Document).primary_key())
                .col(id_column(FileLockRow::Holder))
                .col(ColumnDef::new(FileLockRow::Since).big_integer().not_null())
                .foreign_key(
                    ForeignKey::create()
                        .from(FileLockRow::Table, FileLockRow::Document)
                        .to(DocumentRow::Table, DocumentRow::Id),
                )
                .to_owned(),
        ),
        Step::Index(
            Index::create()
                .name("document_file_lock_by_holder")
                .table(FileLockRow::Table)
                .col(FileLockRow::Holder)
                .to_owned(),
        ),
        Step::Index(
            Index::create()
                .name("document_file_lock_by_since")
                .table(FileLockRow::Table)
                .col(FileLockRow::Since)
                .to_owned(),
        ),
    ]
}

pub(super) fn steps() -> Vec<Step> {
    let mut steps = numbers();
    steps.extend(file_locks());
    steps
}

#[cfg(test)]
mod tests {
    use bb_testing::{TestResult, each_database};
    use jiff::Timestamp;
    use sea_query::{Expr, ExprTrait as _, IntoIden as _, Order, Query};

    use super::super::old_rows::insert;
    use super::super::{Database, latest_version};
    use crate::db::StoredId as _;
    use crate::schema::{DocumentRow, DocumentVersionRow};
    use crate::test_support::at;

    /// The number of this migration.
    const VERSION: i64 = 82;

    #[tokio::test]
    async fn doc_02_migration_82_numbers_the_versions_stored_before_in_their_order() -> TestResult {
        each_database("migration_82_numbers", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(VERSION - 1, at(0)).await?;
            let mut ids = bb_core::id::SequentialIds::default();
            let document = bb_core::id::DocumentId::generate(&mut ids)?;
            let person = bb_core::id::UserId::generate(&mut ids);
            let project = bb_core::id::ProjectId::generate(&mut ids)?;
            insert(
                &database,
                DocumentRow::Table,
                [
                    DocumentRow::Id.into_iden(),
                    DocumentRow::Address.into_iden(),
                    DocumentRow::Project.into_iden(),
                    DocumentRow::Kind.into_iden(),
                    DocumentRow::Name.into_iden(),
                    DocumentRow::MadeBy.into_iden(),
                    DocumentRow::MadeAt.into_iden(),
                    DocumentRow::ChangedBy.into_iden(),
                    DocumentRow::ChangedAt.into_iden(),
                    DocumentRow::Version.into_iden(),
                ],
                [
                    Expr::val(document.stored()),
                    Expr::val("K7Q2XM4T"),
                    Expr::val(project.stored()),
                    Expr::val("page"),
                    Expr::val("Runbook"),
                    Expr::val(person.stored()),
                    Expr::val(0_i64),
                    Expr::val(person.stored()),
                    Expr::val(0_i64),
                    Expr::val(5_i64),
                ],
            )
            .await?;
            // Saved at the versions 1, 3 and 5 of the document: a rename counted in between.
            for record_version in [5_i64, 1, 3] {
                let version = bb_core::id::DocumentVersionId::generate(&mut ids)?;
                insert(
                    &database,
                    DocumentVersionRow::Table,
                    [
                        DocumentVersionRow::Id.into_iden(),
                        DocumentVersionRow::Document.into_iden(),
                        DocumentVersionRow::RecordVersion.into_iden(),
                        DocumentVersionRow::Author.into_iden(),
                        DocumentVersionRow::SavedAt.into_iden(),
                        DocumentVersionRow::Text.into_iden(),
                        DocumentVersionRow::Preview.into_iden(),
                    ],
                    [
                        Expr::val(version.stored()),
                        Expr::val(document.stored()),
                        Expr::val(record_version),
                        Expr::val(person.stored()),
                        Expr::val(Timestamp::UNIX_EPOCH.as_microsecond()),
                        Expr::val("text"),
                        Expr::val("without"),
                    ],
                )
                .await?;
            }
            let applied = database.migrate_until(VERSION, at(1)).await?;
            assert_eq!(applied.last(), Some(&VERSION));
            assert!(latest_version() >= VERSION);
            let mut select = Query::select();
            select
                .columns([
                    DocumentVersionRow::RecordVersion,
                    DocumentVersionRow::Number,
                ])
                .from(DocumentVersionRow::Table)
                .and_where(Expr::col(DocumentVersionRow::Document).eq(document.stored()))
                .order_by(DocumentVersionRow::RecordVersion, Order::Asc);
            let numbered = database
                .fetch_all(&select)
                .await?
                .iter()
                .map(|row| {
                    Ok((
                        row.get::<i64>(DocumentVersionRow::RecordVersion)?,
                        row.get::<i64>(DocumentVersionRow::Number)?,
                    ))
                })
                .collect::<Result<Vec<_>, crate::error::StoreError>>()?;
            assert_eq!(numbered, [(1, 1), (3, 2), (5, 3)]);
            Ok(())
        })
        .await
    }
}
