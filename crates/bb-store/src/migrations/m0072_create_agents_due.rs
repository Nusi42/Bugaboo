//! Migration 72: *Create agents that work for you* on a server made before agents (ADR-0025,
//! amendment M7).
//!
//! The permission came with agents (migration 39), and the starting roles get it on the upgrade of
//! a server whose roles were made before, like *Manage releases* (migration 65): a row says it is
//! due, and the use case of the starting roles gives it at the next start, with its events and its
//! line in the security log, never here. Only a server whose starting roles were made before
//! migration 39 ran gets the row: roles made after it started with the permission, and an
//! administrator who took it away since meant to. And only while no role holds it: a role that
//! holds it was given it by an administrator, who acted already, so what the server has stays
//! (like *Manage releases* and *Share dashboards*, which no role could hold before their
//! migration). The key of the permission is written out here, not read from the program, so the
//! migration stays what it was.

use sea_query::{Expr, ExprTrait as _, Query, SubQueryStatement};

use super::Step;
use crate::schema::{Migration, RolePermissionRow, StartingPermissionDueRow, StartingRolesMadeRow};

/// The key of the permission *Create agents that work for you*, as it is stored.
const CREATE_AGENTS: &str = "create-agents";

/// The migration that brought agents.
const AGENTS: i64 = 39;

pub(super) fn steps() -> Result<Vec<Step>, sea_query::error::Error> {
    let mut agents_came = Query::select();
    agents_came
        .column(Migration::AppliedAt)
        .from(Migration::Table)
        .and_where(Expr::col(Migration::Version).eq(AGENTS));
    let mut held = Query::select();
    held.column(RolePermissionRow::Role)
        .from(RolePermissionRow::Table)
        .and_where(Expr::col(RolePermissionRow::Permission).eq(CREATE_AGENTS));
    let mut made_before = Query::select();
    made_before
        .expr(Expr::val(CREATE_AGENTS))
        .from(StartingRolesMadeRow::Table)
        .and_where(Expr::col(StartingRolesMadeRow::MadeAt).lt(Expr::SubQuery(
            None,
            Box::new(SubQueryStatement::SelectStatement(agents_came)),
        )))
        .and_where(Expr::exists(held).not())
        .limit(1);
    let mut due = Query::insert();
    due.into_table(StartingPermissionDueRow::Table)
        .columns([StartingPermissionDueRow::Permission])
        .select_from(made_before)?;
    Ok(vec![Step::Seed(due)])
}

#[cfg(test)]
mod tests {
    use bb_core::id::RoleId;
    use bb_testing::{TestResult, each_database};
    use jiff::Timestamp;
    use sea_query::{Expr, IntoIden as _, Query};

    use super::super::Database;
    use super::super::old_rows::{insert, old_role};
    use crate::db::{StoredId as _, to_micros};
    use crate::schema::{RolePermissionRow, StartingPermissionDueRow, StartingRolesMadeRow};
    use crate::test_support::at;

    /// The keys of the permissions that are due, in the order of their words.
    async fn due(database: &Database) -> Result<Vec<String>, bb_testing::Failure> {
        let mut due = Query::select();
        due.column(StartingPermissionDueRow::Permission)
            .from(StartingPermissionDueRow::Table);
        Ok(database
            .fetch_all(&due)
            .await?
            .iter()
            .map(|row| row.get::<String>(StartingPermissionDueRow::Permission))
            .collect::<Result<std::collections::BTreeSet<_>, _>>()?
            .into_iter()
            .collect())
    }

    /// Marks the starting roles made at `moment`.
    async fn roles_made(database: &Database, moment: i64) -> TestResult {
        insert(
            database,
            StartingRolesMadeRow::Table,
            [StartingRolesMadeRow::MadeAt.into_iden()],
            [Expr::val(to_micros(at(moment)))],
        )
        .await
    }

    // Roles made before agents came get the permission due; roles made after them do not.
    #[tokio::test]
    async fn cfg_03_migration_72_marks_create_agents_due_for_roles_made_before_agents() -> TestResult
    {
        each_database("migration_72_create_agents_due", async |db| {
            let before = Database::connect(db.url()).await?;
            before.migrate_until(38, at(0)).await?;
            roles_made(&before, 5).await?;
            before.migrate_until(71, at(10)).await?;
            assert!(before.migrate_until(72, at(20)).await?.contains(&72));
            assert_eq!(
                due(&before).await?,
                ["create-agents", "manage-releases", "share-dashboards"]
            );
            Ok(())
        })
        .await?;
        each_database("migration_72_create_agents_not_due", async |db| {
            let after = Database::connect(db.url()).await?;
            after.migrate_until(39, at(0)).await?;
            roles_made(&after, 5).await?;
            assert!(after.migrate_until(72, at(20)).await?.contains(&72));
            assert_eq!(due(&after).await?, ["manage-releases", "share-dashboards"]);
            Ok(())
        })
        .await
    }

    // An administrator who gave the permission to a role before the upgrade acted already: what
    // the server has stays, and nothing is due.
    #[tokio::test]
    async fn cfg_03_migration_72_keeps_create_agents_where_a_role_holds_it() -> TestResult {
        each_database("migration_72_create_agents_held", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(38, at(0)).await?;
            roles_made(&database, 5).await?;
            database.migrate_until(71, at(10)).await?;
            let role = RoleId::from_parts(Timestamp::UNIX_EPOCH, [1; 10])?;
            old_role(&database, role, 0).await?;
            insert(
                &database,
                RolePermissionRow::Table,
                [
                    RolePermissionRow::Role.into_iden(),
                    RolePermissionRow::Permission.into_iden(),
                ],
                [Expr::val(role.stored()), Expr::val("create-agents")],
            )
            .await?;
            assert!(database.migrate_until(72, at(20)).await?.contains(&72));
            assert_eq!(
                due(&database).await?,
                ["manage-releases", "share-dashboards"]
            );
            Ok(())
        })
        .await
    }
}
