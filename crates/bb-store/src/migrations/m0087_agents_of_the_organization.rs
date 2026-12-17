//! Migration 87: agents of the organization (AUTH-08, ADR-0029).
//!
//! The responsible party of an agent is a person or the organization, in the one table of agents:
//! `agent.person` is empty for an agent of the organization, and so is `access_key.owner` for its
//! keys. What such an agent may do is on its own record (its role, what it is for, the most changes
//! of one import, who changed it last), and where its role counts and which groups it is in are two
//! small tables. Two agents of the organization never share a name. No agent changes: every agent
//! there is belongs to a person.
//!
//! PostgreSQL lets a column go of `NOT NULL`. `SQLite` cannot change a column, so both tables are
//! made again under another name with the same columns, the rows are copied, the old table goes and
//! the new one takes its name and its indexes. Nothing refers to `agent`. Two tables refer to
//! `access_key`, so they are made again with it and the old ones go first; foreign keys are
//! checked all the while.

use sea_query::{ForeignKey, ForeignKeyAction, Index, Table};

use super::{Step, id_column};
use crate::db::FixedSql;
use crate::schema::{AgentGroupRow, AgentProjectRow, AgentRow, GroupRow, ProjectRow};

/// Both tables made again with the column that may be empty, with their rows and indexes.
const SQLITE_REBUILD: [&str; 21] = [
    r#"CREATE TABLE "agent_new" ( "id" blob NOT NULL PRIMARY KEY, "person" blob, "name" text NOT NULL, "state" text NOT NULL, "changes_a_minute" integer NOT NULL, "issues_at_once" integer NOT NULL, "attempts_on_one_issue" integer NOT NULL, "offered_to" blob, "made_by" blob NOT NULL, "made_at" integer NOT NULL, "version" integer NOT NULL, "paused_for" text, "may_hand_over" boolean NOT NULL DEFAULT FALSE, "may_undo" boolean NOT NULL DEFAULT FALSE, FOREIGN KEY ("person") REFERENCES "person" ("id"), FOREIGN KEY ("offered_to") REFERENCES "person" ("id"), FOREIGN KEY ("made_by") REFERENCES "person" ("id") )"#,
    r#"INSERT INTO "agent_new" ("id", "person", "name", "state", "changes_a_minute", "issues_at_once", "attempts_on_one_issue", "offered_to", "made_by", "made_at", "version", "paused_for", "may_hand_over", "may_undo") SELECT "id", "person", "name", "state", "changes_a_minute", "issues_at_once", "attempts_on_one_issue", "offered_to", "made_by", "made_at", "version", "paused_for", "may_hand_over", "may_undo" FROM "agent""#,
    r#"DROP TABLE "agent""#,
    r#"ALTER TABLE "agent_new" RENAME TO "agent""#,
    r#"CREATE UNIQUE INDEX "agent_by_person_and_name" ON "agent" ("person", "name")"#,
    r#"CREATE INDEX "agent_by_offered_to" ON "agent" ("offered_to")"#,
    r#"CREATE INDEX "agent_by_maker" ON "agent" ("made_by")"#,
    r#"CREATE TABLE "access_key_new" ( "id" blob NOT NULL PRIMARY KEY, "owner" blob, "name" text NOT NULL, "prefix" text NOT NULL UNIQUE, "secret_hash" blob NOT NULL UNIQUE, "choice" text NOT NULL, "created_at" integer NOT NULL, "expires_at" integer NOT NULL, "last_used_at" integer, "agent" blob, FOREIGN KEY ("owner") REFERENCES "person" ("id") )"#,
    r#"INSERT INTO "access_key_new" ("id", "owner", "name", "prefix", "secret_hash", "choice", "created_at", "expires_at", "last_used_at", "agent") SELECT "id", "owner", "name", "prefix", "secret_hash", "choice", "created_at", "expires_at", "last_used_at", "agent" FROM "access_key""#,
    r#"CREATE TABLE "access_key_permission_new" ( "key" blob NOT NULL, "permission" text NOT NULL, PRIMARY KEY ("key", "permission"), FOREIGN KEY ("key") REFERENCES "access_key_new" ("id") )"#,
    r#"INSERT INTO "access_key_permission_new" ("key", "permission") SELECT "key", "permission" FROM "access_key_permission""#,
    r#"CREATE TABLE "access_key_project_new" ( "key" blob NOT NULL, "project" blob NOT NULL, PRIMARY KEY ("key", "project"), FOREIGN KEY ("key") REFERENCES "access_key_new" ("id"), FOREIGN KEY ("project") REFERENCES "project" ("id") )"#,
    r#"INSERT INTO "access_key_project_new" ("key", "project") SELECT "key", "project" FROM "access_key_project""#,
    r#"DROP TABLE "access_key_permission""#,
    r#"DROP TABLE "access_key_project""#,
    r#"DROP TABLE "access_key""#,
    r#"ALTER TABLE "access_key_new" RENAME TO "access_key""#,
    r#"ALTER TABLE "access_key_permission_new" RENAME TO "access_key_permission""#,
    r#"ALTER TABLE "access_key_project_new" RENAME TO "access_key_project""#,
    r#"CREATE INDEX "access_key_by_owner" ON "access_key" ("owner", "created_at")"#,
    r#"CREATE INDEX "access_key_by_agent" ON "access_key" ("agent")"#,
];

/// The index that the rebuild of the projects of keys makes again.
const KEY_PROJECT_INDEX: &str =
    r#"CREATE INDEX "access_key_project_by_project" ON "access_key_project" ("project")"#;

/// What an agent of the organization holds on its own record, and its unique name.
const SQLITE_COLUMNS: [&str; 7] = [
    r#"ALTER TABLE "agent" ADD COLUMN "purpose" text"#,
    r#"ALTER TABLE "agent" ADD COLUMN "role" blob REFERENCES "role" ("id")"#,
    r#"ALTER TABLE "agent" ADD COLUMN "changes_of_an_import" integer"#,
    r#"ALTER TABLE "agent" ADD COLUMN "changed_by" blob REFERENCES "person" ("id")"#,
    r#"CREATE INDEX "agent_by_role" ON "agent" ("role")"#,
    r#"CREATE INDEX "agent_by_changer" ON "agent" ("changed_by")"#,
    r#"CREATE UNIQUE INDEX "agent_of_the_organization_by_name" ON "agent" ("name") WHERE "person" IS NULL"#,
];

/// The same on PostgreSQL, where the two columns only let go of `NOT NULL`.
const POSTGRES: [&str; 9] = [
    r#"ALTER TABLE "agent" ALTER COLUMN "person" DROP NOT NULL"#,
    r#"ALTER TABLE "access_key" ALTER COLUMN "owner" DROP NOT NULL"#,
    r#"ALTER TABLE "agent" ADD COLUMN "purpose" text"#,
    r#"ALTER TABLE "agent" ADD COLUMN "role" bytea REFERENCES "role" ("id")"#,
    r#"ALTER TABLE "agent" ADD COLUMN "changes_of_an_import" bigint"#,
    r#"ALTER TABLE "agent" ADD COLUMN "changed_by" bytea REFERENCES "person" ("id")"#,
    r#"CREATE INDEX "agent_by_role" ON "agent" ("role")"#,
    r#"CREATE INDEX "agent_by_changer" ON "agent" ("changed_by")"#,
    r#"CREATE UNIQUE INDEX "agent_of_the_organization_by_name" ON "agent" ("name") WHERE "person" IS NULL"#,
];

/// Where the role of an agent counts: each project once, going with the agent and the project.
fn projects() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(AgentProjectRow::Table)
                .col(id_column(AgentProjectRow::Agent))
                .col(id_column(AgentProjectRow::Project))
                .primary_key(
                    Index::create()
                        .col(AgentProjectRow::Agent)
                        .col(AgentProjectRow::Project),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(AgentProjectRow::Table, AgentProjectRow::Agent)
                        .to(AgentRow::Table, AgentRow::Id)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(AgentProjectRow::Table, AgentProjectRow::Project)
                        .to(ProjectRow::Table, ProjectRow::Id)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .to_owned(),
        ),
        Step::Index(
            Index::create()
                .name("agent_project_by_project")
                .table(AgentProjectRow::Table)
                .col(AgentProjectRow::Project)
                .to_owned(),
        ),
    ]
}

/// The groups of an agent: each group once, going with the agent and the group.
fn groups() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(AgentGroupRow::Table)
                .col(id_column(AgentGroupRow::Agent))
                .col(id_column(AgentGroupRow::Group))
                .primary_key(
                    Index::create()
                        .col(AgentGroupRow::Agent)
                        .col(AgentGroupRow::Group),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(AgentGroupRow::Table, AgentGroupRow::Agent)
                        .to(AgentRow::Table, AgentRow::Id)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .foreign_key(
                    ForeignKey::create()
                        .from(AgentGroupRow::Table, AgentGroupRow::Group)
                        .to(GroupRow::Table, GroupRow::Id)
                        .on_delete(ForeignKeyAction::Cascade),
                )
                .to_owned(),
        ),
        Step::Index(
            Index::create()
                .name("agent_group_by_group")
                .table(AgentGroupRow::Table)
                .col(AgentGroupRow::Group)
                .to_owned(),
        ),
    ]
}

pub(super) fn steps() -> Vec<Step> {
    let sqlite = SQLITE_REBUILD
        .into_iter()
        .chain([KEY_PROJECT_INDEX])
        .chain(SQLITE_COLUMNS)
        .collect();
    let mut steps = vec![Step::Sql(FixedSql {
        sqlite,
        postgres: POSTGRES.to_vec(),
    })];
    steps.extend(projects());
    steps.extend(groups());
    steps
}

#[cfg(test)]
#[path = "../tests/agents_of_the_organization_migration.rs"]
mod tests;
