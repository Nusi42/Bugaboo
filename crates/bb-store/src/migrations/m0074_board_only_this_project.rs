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
    use bb_testing::{TestResult, each_database};

    use super::super::Database;
    use super::super::old_rows::old_saved_list_upgraded;

    #[tokio::test]
    async fn plan_06_migration_74_starts_every_saved_board_with_only_this_project_off() -> TestResult
    {
        each_database("migration_74_only_project", async |db| {
            let database = Database::connect(db.url()).await?;
            // Whatever migrations come between, this one is among those run.
            let upgraded = old_saved_list_upgraded(&database).await?;
            assert!(upgraded.ran.contains(&74));
            assert!(!upgraded.kept.board.only_this_project);
            Ok(())
        })
        .await
    }
}
