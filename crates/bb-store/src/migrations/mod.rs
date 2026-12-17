//! Migrations: numbered, forward-only Rust code that builds the schema with the query builder, so
//! one definition runs on SQLite and PostgreSQL (ADR-0003, DATA-MIGRATIONS).
//!
//! Each applied migration is recorded in the `migration` table with its name and a checksum of
//! its steps. The program refuses to start when the database has a migration it does not know (it
//! was changed by a newer Bugaboo), or one whose name or checksum differs from the migration of the
//! same number in this program (somebody changed an applied migration). Applying runs inside a
//! transaction that also takes the write lock (SQLite) or an advisory lock (PostgreSQL) and reads
//! the record of applied migrations again inside it, so two processes that start at the same
//! moment cannot both apply the same migration.
//!
//! Whether migrations are due is decided by the set of migrations applied, never by the newest
//! one alone: a database can lack a migration older than its newest (see below). A start that
//! finds migrations due on a database that has some already makes a backup first and puts it back
//! when a migration fails (`upgrade.rs`, ADR-0046 decision 5).
//!
//! Migrations that are given out to work packages built at the same time must not depend on each
//! other: a database can get them in either order (a database that has number 19 may get 18 later,
//! and the other way round), so each one builds only on the migrations before the numbers given out.

use bb_core::migration::MigrationRecord;
use bb_core::security_log::Digest;
use jiff::Timestamp;
use sea_query::{
    ColumnDef, DeleteStatement, IndexCreateStatement, IndexDropStatement, InsertStatement,
    PostgresQueryBuilder, QueryStatementWriter, SqliteQueryBuilder, TableAlterStatement,
    TableCreateStatement, TableRenameStatement, UpdateStatement,
};
use sha2::{Digest as _, Sha256};

use crate::db::{Database, FixedSql, Transaction};
use crate::error::StoreError;
use crate::locks::LockClass;
use list::ALL;

mod list;
mod m0001_initial;
mod m0002_sign_in;
mod m0003_policy;
mod m0004_settings;
mod m0005_projects;
mod m0006_access_keys;
mod m0007_issues;
mod m0008_editing;
mod m0009_fields;
mod m0010_relations;
mod m0011_tags;
mod m0012_layouts;
mod m0013_job_kinds;
mod m0014_names;
mod m0015_workflows;
mod m0016_files;
mod m0017_notifications;
mod m0018_offers;
mod m0019_layout_off_fields;
mod m0020_mention_read_at;
mod m0021_kebab_words;
mod m0022_text_index;
mod m0023_search_indexes;
mod m0024_saved_searches;
mod m0025_text_in_nfc;
mod m0026_name_key;
mod m0027_person_setting_version;
mod m0028_person_setting_counter;
mod m0029_notification_by_time;
mod m0030_saved_search_spacing;
mod m0031_time_entries;
mod m0032_working_hours;
mod m0033_issue_estimates;
mod m0034_layout_time_fields;
mod m0035_choice_numbers;
mod m0036_issue_totals_index;
mod m0037_ai_agreement;
mod m0038_ai_tools;
mod m0039_agents;
mod m0040_runs;
mod m0041_assistant_references;
mod m0042_agent_work;
mod m0043_oauth;
mod m0044_shown_moments;
mod m0045_agent_pause;
mod m0046_answer_time;
mod m0047_work_project;
mod m0048_rules_hand_over;
mod m0049_dates_and_date_effect;
mod m0050_work_times;
mod m0051_own_themes;
mod m0052_time_factor_and_accepted_warnings;
mod m0053_issue_dates_index;
mod m0054_backup_runs;
mod m0055_data_exports;
mod m0056_keeping;
mod m0057_person_standing;
mod m0058_e_mail_changes;
mod m0059_ai_switches_kept;
mod m0060_standing_by_optional;
mod m0061_agent_requests;
mod m0062_agent_switches;
mod m0063_timer_by_issue;
mod m0064_walk_index;
mod m0065_releases;
mod m0066_board_calendar_card;
mod m0067_dashboards;
mod m0068_search_mail;
mod m0069_pins;
mod m0070_deadline_drivers;
mod m0071_proposal_by_rule;
mod m0072_create_agents_due;
mod m0073_text_index_keeps_its_pages;
mod m0074_board_only_this_project;
mod m0075_view_options_and_accepted_causes;
mod m0076_documents;
mod m0077_file_check;
mod m0079_restricted_documents;
mod m0080_document_links;
mod m0081_document_texts;
mod m0082_file_locks_and_keeping;
mod m0084_recently_opened;
mod m0087_agents_of_the_organization;
mod m0088_encrypted_backups;
mod release_layouts;

pub(crate) use m0057_person_standing::VERSION as REPLAY_WAITING_FROM;
#[cfg(test)]
mod old_rows;
mod record;
mod upgrade;

pub(crate) use record::read_applied;
use record::{record, record_table};

pub use upgrade::{Due, Upgrade, UpgradeError};

/// A column that holds the ID of a record: 16 bytes, never empty.
pub(super) fn id_column(name: impl sea_query::Iden + 'static) -> ColumnDef {
    let mut column = ColumnDef::new(name);
    column.blob().not_null();
    column
}

/// One step of a migration.
pub(crate) enum Step {
    /// Create a table.
    Table(TableCreateStatement),
    /// Create an index.
    Index(IndexCreateStatement),
    /// Insert rows the program relies on, or rows copied from another table.
    Seed(InsertStatement),
    /// Insert rows that carry the moment the migration is applied (the checksum takes Unix time 0).
    SeedAt(Box<SeedAtMoment>),
    /// Change a table (take a column away).
    Alter(TableAlterStatement),
    /// Delete rows that no longer have a meaning.
    Delete(DeleteStatement),
    /// Rewrite values the program names differently now.
    Update(UpdateStatement),
    /// Give a table the name the program calls it now.
    Rename(TableRenameStatement),
    /// Take an index away that a later rule no longer wants (a unique key that became a rule of
    /// the program).
    DropIndex(IndexDropStatement),
    /// Statements that only one database knows (a virtual table, a generated column).
    Sql(FixedSql),
    /// Rows made by the code from the rows that are there, a page at a time.
    Fill(Fill),
}

/// The fills of data that a migration runs (`Step::Fill`), each named once: the name is what the
/// checksum of the migration takes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Fill {
    /// The index of the walk of a person's data, from the rows that can name a person (migration
    /// 64, `walk_index::fill`).
    RowNamingPersons,
}

impl Fill {
    /// The name the checksum takes.
    const fn name(self) -> &'static str {
        match self {
            Self::RowNamingPersons => "walk-index",
        }
    }

    async fn run(self, transaction: &mut Transaction) -> Result<(), StoreError> {
        match self {
            Self::RowNamingPersons => crate::walk_index::fill(transaction).await,
        }
    }
}

/// The statement of a [`Step::SeedAt`] for the moment the migration is applied.
type SeedAtMoment =
    dyn Fn(Timestamp) -> Result<InsertStatement, sea_query::error::Error> + Send + Sync;

/// A statement of data as both databases get it, for the checksum.
fn texts_of(statement: &impl QueryStatementWriter) -> [String; 2] {
    [
        statement.to_string(SqliteQueryBuilder),
        statement.to_string(PostgresQueryBuilder),
    ]
}

/// One migration.
#[derive(Clone, Copy)]
struct Definition {
    version: i64,
    name: &'static str,
    steps: fn() -> Result<Vec<Step>, sea_query::error::Error>,
}

impl Definition {
    fn steps(&self) -> Result<Vec<Step>, StoreError> {
        (self.steps)().map_err(|_| StoreError::Corrupt("a migration"))
    }

    /// A hash of the number, the name and the statements of every step, as both databases
    /// get them.
    fn checksum(&self) -> Result<Digest, StoreError> {
        let mut hasher = Sha256::new();
        hasher.update(self.version.to_be_bytes());
        hasher.update(self.name.as_bytes());
        for step in self.steps()? {
            let texts = match &step {
                Step::Table(statement) => [
                    statement.build(SqliteQueryBuilder),
                    statement.build(PostgresQueryBuilder),
                ],
                Step::Index(statement) => [
                    statement.build(SqliteQueryBuilder),
                    statement.build(PostgresQueryBuilder),
                ],
                Step::Seed(statement) => texts_of(statement),
                Step::SeedAt(statement) => texts_of(
                    &statement(Timestamp::UNIX_EPOCH)
                        .map_err(|_| StoreError::Corrupt("a migration"))?,
                ),
                Step::Alter(statement) => [
                    statement.build(SqliteQueryBuilder),
                    statement.build(PostgresQueryBuilder),
                ],
                Step::Delete(statement) => texts_of(statement),
                Step::Update(statement) => texts_of(statement),
                Step::Rename(statement) => [
                    statement.build(SqliteQueryBuilder),
                    statement.build(PostgresQueryBuilder),
                ],
                Step::DropIndex(statement) => [
                    statement.build(SqliteQueryBuilder),
                    statement.build(PostgresQueryBuilder),
                ],
                Step::Sql(sql) => sql.texts(),
                Step::Fill(fill) => [fill.name().to_owned(), fill.name().to_owned()],
            };
            for text in texts {
                hasher.update(u64::try_from(text.len()).unwrap_or(u64::MAX).to_be_bytes());
                hasher.update(text.as_bytes());
            }
        }
        Ok(Digest::new(hasher.finalize().into()))
    }
}

/// Every migration this program knows, with its name and checksum: what the migrations of a backup
/// are held against before it is restored (ADR-0046, decision 4).
///
/// # Errors
/// [`StoreError::Corrupt`] when a migration cannot be built (never, by the tests).
pub fn known_migrations() -> Result<Vec<(i64, &'static str, Digest)>, StoreError> {
    ALL.iter()
        .map(|definition| Ok((definition.version, definition.name, definition.checksum()?)))
        .collect()
}

/// The number of the newest migration this program knows.
#[must_use]
pub fn latest_version() -> i64 {
    newest_of(ALL)
}

/// The number of the newest migration of `list`.
fn newest_of(list: &[Definition]) -> i64 {
    list.iter()
        .map(|definition| definition.version)
        .max()
        .unwrap_or(0)
}

/// How the schema of a database stands to the program that opened it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchemaState {
    /// Every migration the program has is applied.
    Current,
    /// The program has migrations the database has not (newer ones, or one older than its newest):
    /// a start of the server applies them.
    Older,
    /// A newer program changed the database: this one must not work on it.
    Newer,
}

/// Whether what the database recorded is what the program with the migrations `list` has.
fn check(list: &[Definition], applied: &[MigrationRecord]) -> Result<(), StoreError> {
    let known = newest_of(list);
    if let Some(newest) = applied.iter().map(|record| record.version).max()
        && newest > known
    {
        return Err(StoreError::SchemaTooNew {
            found: newest,
            known,
        });
    }
    for record in applied {
        let definition = list
            .iter()
            .find(|definition| definition.version == record.version)
            .ok_or(StoreError::MigrationMismatch {
                version: record.version,
            })?;
        if definition.name != record.name.as_str() || definition.checksum()? != record.checksum {
            return Err(StoreError::MigrationMismatch {
                version: record.version,
            });
        }
    }
    Ok(())
}

impl Database {
    /// How the schema stands to this program, without changing anything: the one place that
    /// decides (commands that look after an installation and migrate nothing ask it).
    ///
    /// # Errors
    /// [`StoreError::MigrationMismatch`] when a recorded migration is not the one this program has,
    /// and when the database fails.
    pub async fn schema_state(&self) -> Result<SchemaState, StoreError> {
        state_of(ALL, &self.applied_migrations().await?)
    }

    /// Brings the schema up to date (`now` is what gets recorded) and returns the numbers of the
    /// migrations it applied. Afterwards it gives the people with an empty name key their key
    /// ([`Database::fill_name_keys`], migration 26).
    ///
    /// # Errors
    /// Fails with [`StoreError::SchemaTooNew`] when the database was changed by a newer program,
    /// with [`StoreError::MigrationMismatch`] when a recorded migration is not the one this
    /// program has, and when the database fails.
    pub async fn migrate(&self, now: Timestamp) -> Result<Vec<i64>, StoreError> {
        self.migrate_list(ALL, now).await
    }

    /// [`Database::migrate`] with the migrations `list`: the program's, or those of a test.
    async fn migrate_list(
        &self,
        list: &[Definition],
        now: Timestamp,
    ) -> Result<Vec<i64>, StoreError> {
        let done = self.migrate_through(list, i64::MAX, now).await?;
        // Data that the migrations only mark, made with the code that runs (migration 26).
        self.fill_name_keys().await?;
        Ok(done)
    }

    /// Brings the schema up to migration `last` and no further: the database of an older
    /// version, for the tests of an upgrade.
    ///
    /// # Errors
    /// The same as [`Database::migrate`].
    #[cfg(any(test, feature = "testing"))]
    pub async fn migrate_up_to(&self, last: i64, now: Timestamp) -> Result<Vec<i64>, StoreError> {
        self.migrate_until(last, now).await
    }

    #[cfg(any(test, feature = "testing"))]
    async fn migrate_until(&self, last: i64, now: Timestamp) -> Result<Vec<i64>, StoreError> {
        self.migrate_through(ALL, last, now).await
    }

    /// Starts a transaction that looks at or changes the schema, after every other program that
    /// migrates this database now ([`while_others_migrate`]). `known` is the number of recorded
    /// migrations the caller saw last, if it saw it; PostgreSQL never answers busy, so there no
    /// number is read at all.
    async fn begin_migrating(&self, known: Option<usize>) -> Result<Transaction, StoreError> {
        if self.dialect() == crate::Dialect::Postgres {
            return self.begin().await;
        }
        while_others_migrate(
            || self.begin(),
            // A record that cannot be read is not made yet: nothing was applied.
            || async { self.applied_migrations().await.map_or(0, |list| list.len()) },
            known,
        )
        .await
    }

    /// Applies the migrations of `list` up to number `last`, one transaction each.
    async fn migrate_through(
        &self,
        migrations: &[Definition],
        last: i64,
        now: Timestamp,
    ) -> Result<Vec<i64>, StoreError> {
        let mut done = Vec::new();
        let mut known = None;
        loop {
            // One transaction for each migration, so a failure keeps the ones before it.
            let mut transaction = self.begin_migrating(known).await?;
            let (recorded, applied) = apply_next(
                &mut transaction,
                migrations,
                &|version| version <= last,
                now,
            )
            .await?;
            transaction.commit().await?;
            known = Some(recorded);
            match applied {
                Some(version) => done.push(version),
                None => return Ok(done),
            }
        }
    }
}

/// Tries `begin` again when the database stayed busy, for as long as the number of migrations
/// `recorded` grows. It is read only on a busy answer and compared with `known`, the number the
/// caller saw last (after its own migration before, at no cost); a caller that saw none has it
/// read once before the first try. So a program that stalled while migrating costs one busy wait,
/// not two, and a quiet database no statement for each migration.
///
/// A program that migrates a SQLite file takes the write lock again right after each migration, and
/// SQLite asks for the lock only now and then, so another one may be passed by until all are
/// applied: longer than the busy timeout, which is meant for one change. PostgreSQL lets them in
/// by turns (the advisory lock) and never answers busy.
async fn while_others_migrate<T, Begun, Recorded>(
    begin: impl Fn() -> Begun,
    recorded: impl Fn() -> Recorded,
    known: Option<usize>,
) -> Result<T, StoreError>
where
    Begun: Future<Output = Result<T, StoreError>>,
    Recorded: Future<Output = usize>,
{
    let mut known = match known {
        Some(known) => known,
        None => recorded().await,
    };
    loop {
        match begin().await {
            Err(StoreError::Busy) => {
                let now = recorded().await;
                if now <= known {
                    return Err(StoreError::Busy);
                }
                known = now;
            }
            other => return other,
        }
    }
}

/// Applies exactly the migrations `versions` and no other, inside `transaction`: the schema of
/// the database a backup was made from, which the rows of its copy are put back into before the
/// migrations it lacks run (ADR-0046, decision 4). Nothing of it stays when the transaction is
/// not committed.
pub(crate) async fn migrate_only_in(
    transaction: &mut Transaction,
    versions: &[i64],
    now: Timestamp,
) -> Result<Vec<i64>, StoreError> {
    let mut done = Vec::new();
    while let (_, Some(version)) = apply_next(
        transaction,
        ALL,
        &|version| versions.contains(&version),
        now,
    )
    .await?
    {
        done.push(version);
    }
    Ok(done)
}

/// How the migrations `applied` stand to the program with the migrations `list`.
fn state_of(list: &[Definition], applied: &[MigrationRecord]) -> Result<SchemaState, StoreError> {
    match check(list, applied) {
        Err(StoreError::SchemaTooNew { .. }) => Ok(SchemaState::Newer),
        Err(other) => Err(other),
        Ok(()) => Ok(if lacks_some(list, applied) {
            SchemaState::Older
        } else {
            SchemaState::Current
        }),
    }
}

/// Whether the migrations `applied` lack one of `list`: the one comparison of the two sets.
fn lacks_some(list: &[Definition], applied: &[MigrationRecord]) -> bool {
    list.iter()
        .any(|definition| !is_applied(applied, definition.version))
}

fn is_applied(applied: &[MigrationRecord], version: i64) -> bool {
    applied.iter().any(|record| record.version == version)
}

/// Applies the oldest migration of `list` that is `wanted` and not applied yet, inside
/// `transaction`, and returns its number (`None` when there is none) with the number of migrations
/// recorded once the transaction is committed.
async fn apply_next(
    transaction: &mut Transaction,
    list: &[Definition],
    wanted: &(dyn Fn(i64) -> bool + Sync),
    now: Timestamp,
) -> Result<(usize, Option<i64>), StoreError> {
    transaction.advisory_lock(LockClass::Migration, 0).await?;
    transaction.execute_schema(&record_table()).await?;
    let applied = read_applied(transaction).await?;
    check(list, &applied)?;
    let Some(next) = list
        .iter()
        .filter(|definition| {
            wanted(definition.version) && !is_applied(&applied, definition.version)
        })
        .min_by_key(|definition| definition.version)
    else {
        return Ok((applied.len(), None));
    };
    for step in next.steps()? {
        match step {
            Step::Table(statement) => transaction.execute_schema(&statement).await?,
            Step::Index(statement) => transaction.execute_schema(&statement).await?,
            Step::Alter(statement) => transaction.execute_schema(&statement).await?,
            Step::Seed(statement) => {
                transaction.execute(&statement).await?;
            }
            Step::SeedAt(statement) => {
                let statement = statement(now).map_err(|_| StoreError::Corrupt("a migration"))?;
                transaction.execute(&statement).await?;
            }
            Step::Delete(statement) => {
                transaction.execute(&statement).await?;
            }
            Step::Update(statement) => {
                transaction.execute(&statement).await?;
            }
            Step::Rename(statement) => transaction.execute_schema(&statement).await?,
            Step::DropIndex(statement) => transaction.execute_schema(&statement).await?,
            Step::Sql(sql) => transaction.execute_fixed(&sql).await?,
            Step::Fill(fill) => fill.run(transaction).await?,
        }
    }
    record(transaction, next, now).await?;
    Ok((applied.len() + 1, Some(next.version)))
}

#[cfg(test)]
mod tests;
