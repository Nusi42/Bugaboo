//! Migration 84: what a person opened last (CFG-03, ADR-0050, decision 6).
//!
//! One row for each issue or document a person opened among their last few. Opening a thing again
//! changes its row, so the key is the person with the kind and the record; the index on the person
//! with the time finds the newest of a person, which *Home* and quick search read. The record has no
//! reference: it is a row of one of two tables, and a row for something that is gone is left out
//! of every answer and falls out of the last few by itself.

use sea_query::{ColumnDef, Index, Table};

use super::{Step, id_column};
use crate::schema::OpenedRow;

pub(super) fn steps() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(OpenedRow::Table)
                .col(id_column(OpenedRow::Person))
                .col(ColumnDef::new(OpenedRow::Kind).text().not_null())
                .col(id_column(OpenedRow::Target))
                .col(ColumnDef::new(OpenedRow::OpenedAt).big_integer().not_null())
                .primary_key(
                    Index::create()
                        .col(OpenedRow::Person)
                        .col(OpenedRow::Kind)
                        .col(OpenedRow::Target),
                )
                .to_owned(),
        ),
        Step::Index(
            Index::create()
                .name("recently_opened_by_person_and_time")
                .table(OpenedRow::Table)
                .col(OpenedRow::Person)
                .col(OpenedRow::OpenedAt)
                .to_owned(),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use bb_app::recently_opened::OpenedStore as _;
    use bb_core::id::UserId;
    use bb_testing::{TestResult, each_database};

    use super::super::Database;
    use crate::auth::AuthStorage;
    use crate::test_support::at;

    #[tokio::test]
    async fn cfg_03_migration_84_makes_the_table_of_what_a_person_opened() -> TestResult {
        each_database("migration_84_recently_opened", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(82, at(0)).await?;
            assert_eq!(database.migrate_until(84, at(1)).await?, [84]);
            let mut read = database.begin_read().await?;
            let person = UserId::from_random([9; 16]);
            assert!(
                AuthStorage::opened_by_in(&mut read, person)
                    .await?
                    .is_empty()
            );
            Ok(())
        })
        .await
    }
}
