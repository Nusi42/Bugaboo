//! Migration 73: PostgreSQL's automatic vacuum no longer cuts the end off the table of the text
//! index (architecture section 11, *The long run*).
//!
//! The text index is written with every change of a text and emptied of the old rows as often, so
//! the automatic vacuum finds empty pages at its end and gives them back to the system. To do that
//! it takes a lock that stops every read of the table until it is done, and under a heavy load of
//! writes that wait reached the two seconds a search may take: the long run of ten people saw a
//! search refused as too slow right after such a vacuum. The pages stay in the table and are used
//! again by the next rows. SQLite has no such vacuum, so its side changes nothing.

use super::Step;
use crate::db::FixedSql;

/// The setting of the table that keeps its empty pages (PostgreSQL).
pub(super) const KEEP_PAGES: &str = "ALTER TABLE text_index SET (vacuum_truncate = off)";

pub(super) fn steps() -> Vec<Step> {
    vec![Step::Sql(FixedSql {
        sqlite: Vec::new(),
        postgres: vec![KEEP_PAGES],
    })]
}

#[cfg(test)]
mod tests {
    use bb_testing::{DatabaseKind, TestResult, each_database};
    use sea_query::{Alias, Expr, ExprTrait as _, Iden, Query};

    use super::super::Database;
    use crate::test_support::at;

    /// The name of what the catalog answers.
    #[derive(Clone, Copy, Iden)]
    enum Answer {
        Settings,
    }

    /// The storage settings of the table of the text index, as PostgreSQL keeps them.
    async fn settings_of_the_text_index(
        database: &Database,
    ) -> Result<String, bb_testing::Failure> {
        let mut select = Query::select();
        select
            .expr_as(
                Expr::cust("coalesce(array_to_string(reloptions, ','), '')"),
                Answer::Settings,
            )
            .from((Alias::new("pg_catalog"), Alias::new("pg_class")))
            .and_where(Expr::col(Alias::new("relname")).eq("text_index"))
            .and_where(Expr::cust("relnamespace = current_schema()::regnamespace"));
        Ok(database
            .fetch_optional(&select)
            .await?
            .ok_or("no table of the text index")?
            .get::<String>(Answer::Settings)?)
    }

    // After migration 73 the automatic vacuum of PostgreSQL keeps the empty pages of the text
    // index, so it never stops the searches with the lock that cutting them off takes.
    #[tokio::test]
    async fn qry_01_migration_73_keeps_the_empty_pages_of_the_text_index() -> TestResult {
        each_database("migration_73_text_index_pages", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(72, at(0)).await?;
            assert!(database.migrate(at(10)).await?.contains(&73));
            if db.kind() == DatabaseKind::Postgres {
                assert_eq!(
                    settings_of_the_text_index(&database).await?,
                    "vacuum_truncate=off"
                );
            }
            Ok(())
        })
        .await
    }
}
