//! Migration 70: the switch *Deadline drivers* of the timeline of a saved search (PLAN-05, ADR-0043,
//! amendment of 2026-11-24), kept with the options of its timeline like *Plan by effort*. Every
//! search kept before has it off.

use sea_query::{ColumnDef, Table};

use super::Step;
use crate::schema::SavedSearchRow;

pub(super) fn steps() -> Vec<Step> {
    let mut drivers = ColumnDef::new(SavedSearchRow::DeadlineDrivers);
    drivers.boolean().not_null().default(false);
    vec![Step::Alter(
        Table::alter()
            .table(SavedSearchRow::Table)
            .add_column(drivers)
            .to_owned(),
    )]
}

#[cfg(test)]
mod tests {
    use bb_core::saved_search::TimelineOptions;
    use bb_testing::{TestResult, each_database};

    use super::super::Database;
    use super::super::old_rows::old_saved_list_upgraded;

    #[tokio::test]
    async fn plan_05_migration_70_starts_every_saved_search_with_deadline_drivers_off() -> TestResult
    {
        each_database("migration_70_drivers", async |db| {
            let database = Database::connect(db.url()).await?;
            // Whatever migrations come between, this one is among those run.
            let upgraded = old_saved_list_upgraded(&database).await?;
            assert!(upgraded.ran.contains(&70));
            assert_eq!(upgraded.kept.timeline, TimelineOptions::default());
            assert!(!upgraded.kept.timeline.deadline_drivers);
            Ok(())
        })
        .await
    }
}
