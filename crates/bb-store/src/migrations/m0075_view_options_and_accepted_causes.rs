//! Migration 75: an accepted plan warning is kept for its cause (PLAN-13, ADR-0043, amendment M11).
//!
//! *Keep and accept* was kept for each issue and kind, so accepting a *Delay* after the date of a
//! release also faded a *Delay* after an issue it waits for. A row now names its cause as well
//! (`bb_core::plan::warning::WarningCause`): a *Delay* comes after an issue it waits for, after a
//! sub-issue or after the date of its release, and every other kind has one cause. A *Delay*
//! accepted before faded every cause, so it becomes one row for each of the three, and nothing
//! comes back after the upgrade; a row of any other kind gets the one cause.
//!
//! The cause joins the primary key. SQLite cannot change a primary key, so the table is made again
//! under another name with the new column, the rows are copied, the old table goes and the new one
//! takes its name and the index of the walk of a person's data (migration 64). Nothing refers to
//! the table, so it can go while foreign keys are checked. PostgreSQL adds the column, the rows
//! and the new key in place.

use super::Step;
use crate::db::FixedSql;

/// The table made again with the cause in its key, its rows copied (an accepted *Delay* once for
/// each of its three causes, every other kind with its one cause), and the index of the walk of a
/// person's data.
const SQLITE_REBUILD: [&str; 6] = [
    r#"CREATE TABLE "accepted_warning_new" ( "issue" blob NOT NULL, "kind" text NOT NULL, "cause" text NOT NULL, "start_date" integer, "due_date" integer, "accepted_by" blob NOT NULL, "accepted_at" integer NOT NULL, PRIMARY KEY ("issue", "kind", "cause"), FOREIGN KEY ("issue") REFERENCES "issue" ("id") )"#,
    r#"INSERT INTO "accepted_warning_new" ("issue", "kind", "cause", "start_date", "due_date", "accepted_by", "accepted_at") SELECT "issue", "kind", 'only', "start_date", "due_date", "accepted_by", "accepted_at" FROM "accepted_warning" WHERE "kind" <> 'delay'"#,
    r#"INSERT INTO "accepted_warning_new" ("issue", "kind", "cause", "start_date", "due_date", "accepted_by", "accepted_at") SELECT "issue", "kind", "causes"."cause", "start_date", "due_date", "accepted_by", "accepted_at" FROM "accepted_warning", (SELECT 'dependency' AS "cause" UNION ALL SELECT 'sub-issue' UNION ALL SELECT 'release') AS "causes" WHERE "kind" = 'delay'"#,
    r#"DROP TABLE "accepted_warning""#,
    r#"ALTER TABLE "accepted_warning_new" RENAME TO "accepted_warning""#,
    r#"CREATE INDEX "accepted_warning_by_person" ON "accepted_warning" ("accepted_by")"#,
];

/// The column with the one cause for every row there is, a row for each of the three causes of an
/// accepted *Delay* in place of its row, and the key that takes the cause.
const POSTGRES_ALTER: [&str; 6] = [
    r#"ALTER TABLE "accepted_warning" ADD COLUMN "cause" text NOT NULL DEFAULT 'only'"#,
    r#"ALTER TABLE "accepted_warning" ALTER COLUMN "cause" DROP DEFAULT"#,
    r#"ALTER TABLE "accepted_warning" DROP CONSTRAINT "accepted_warning_pkey""#,
    r#"INSERT INTO "accepted_warning" ("issue", "kind", "cause", "start_date", "due_date", "accepted_by", "accepted_at") SELECT "issue", "kind", "causes"."cause", "start_date", "due_date", "accepted_by", "accepted_at" FROM "accepted_warning", (SELECT 'dependency' AS "cause" UNION ALL SELECT 'sub-issue' UNION ALL SELECT 'release') AS "causes" WHERE "kind" = 'delay' AND "accepted_warning"."cause" = 'only'"#,
    r#"DELETE FROM "accepted_warning" WHERE "kind" = 'delay' AND "cause" = 'only'"#,
    r#"ALTER TABLE "accepted_warning" ADD PRIMARY KEY ("issue", "kind", "cause")"#,
];

pub(super) fn steps() -> Vec<Step> {
    vec![Step::Sql(FixedSql {
        sqlite: SQLITE_REBUILD.to_vec(),
        postgres: POSTGRES_ALTER.to_vec(),
    })]
}

#[cfg(test)]
mod tests {
    use bb_core::id::UserId;
    use bb_core::plan::warning::{WarningCause, WarningKind};
    use bb_testing::{TestResult, each_database};
    use sea_query::{Expr, IntoIden as _};

    use super::super::Database;
    use super::super::old_rows::insert;
    use crate::db::{StoredId as _, to_micros};
    use crate::schema::AcceptedWarningRow;
    use crate::test_support::{at, insert_old_task};

    #[tokio::test]
    async fn plan_13_an_accepted_warning_stored_before_the_upgrade_stays_accepted_for_every_cause()
    -> TestResult {
        each_database("migration_75_accepted_causes", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(74, at(0)).await?;
            let issue = insert_old_task(&database).await?;
            let lea = UserId::from_random([9; 16]);
            // A *Delay* and an *Away* accepted before the cause was kept.
            for kind in [WarningKind::Delay, WarningKind::Away] {
                insert(
                    &database,
                    AcceptedWarningRow::Table,
                    [
                        AcceptedWarningRow::Issue.into_iden(),
                        AcceptedWarningRow::Kind.into_iden(),
                        AcceptedWarningRow::StartDate.into_iden(),
                        AcceptedWarningRow::DueDate.into_iden(),
                        AcceptedWarningRow::AcceptedBy.into_iden(),
                        AcceptedWarningRow::AcceptedAt.into_iden(),
                    ],
                    [
                        Expr::val(issue.stored()),
                        Expr::val(kind.code()),
                        Expr::val(Option::<i64>::None),
                        Expr::val(Option::<i64>::None),
                        Expr::val(lea.stored()),
                        Expr::val(to_micros(at(0))),
                    ],
                )
                .await?;
            }
            database.migrate(at(1)).await?;
            let mut kept: Vec<(WarningKind, WarningCause)> = database
                .stored_accepted_warnings(issue)
                .await?
                .iter()
                .map(|accepted| {
                    assert_eq!(accepted.accepted_by, lea);
                    (accepted.kind, accepted.cause)
                })
                .collect();
            kept.sort_by_key(|(kind, cause)| (kind.code(), cause.code()));
            // The *Delay* faded every cause, so it stays accepted for each; *Away* has one.
            assert_eq!(
                kept,
                [
                    (WarningKind::Away, WarningCause::Only),
                    (WarningKind::Delay, WarningCause::Dependency),
                    (WarningKind::Delay, WarningCause::Release),
                    (WarningKind::Delay, WarningCause::SubIssue),
                ]
            );
            Ok(())
        })
        .await
    }
}
