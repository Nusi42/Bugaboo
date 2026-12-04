//! Migration 74: the switch *Only this project* of the board of a saved search (PLAN-06, PRJ-06,
//! ADR-0034, amendment of 2026-11-24), kept with the options of its board like the card limits.
//! Every search kept before has it off, so its board still covers the sub-projects.

use sea_query::{ColumnDef, Table};

use super::Step;
use crate::schema::SavedSearchRow;

pub(super) fn steps() -> Vec<Step> {
    let mut only = ColumnDef::new(SavedSearchRow::BoardOnlyThisProject);
    only.boolean().not_null().default(false);
    vec![Step::Alter(
        Table::alter()
            .table(SavedSearchRow::Table)
            .add_column(only)
            .to_owned(),
    )]
}

#[cfg(test)]
mod tests {
    use bb_app::saved_searches::SavedSearchStore as _;
    use bb_core::id::{SavedSearchId, UserId};
    use bb_testing::{TestResult, each_database};
    use jiff::Timestamp;

    use super::super::Database;
    use super::super::old_rows::old_saved_list;
    use crate::auth::AuthStorage;
    use crate::test_support::at;

    #[tokio::test]
    async fn plan_06_migration_74_starts_every_saved_board_with_only_this_project_off() -> TestResult
    {
        each_database("migration_74_only_project", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(66, at(0)).await?;
            let search = SavedSearchId::from_parts(Timestamp::UNIX_EPOCH, [7; 10])?;
            let maker = UserId::from_random([9; 16]);
            old_saved_list(&database, search, maker).await?;
            // Whatever migrations come between, migration 74 is among those run.
            assert!(database.migrate(at(1)).await?.contains(&74));
            let mut read = database.begin_read().await?;
            let kept = AuthStorage::saved_search_in(&mut read, search)
                .await?
                .ok_or("the saved search is gone")?;
            assert!(!kept.board.only_this_project);
            Ok(())
        })
        .await
    }
}
