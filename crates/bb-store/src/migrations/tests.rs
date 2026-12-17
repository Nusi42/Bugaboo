use bb_testing::{TestResult, each_database};
use sea_query::{Alias, ColumnDef, Expr, ExprTrait as _, Query, Table};

use super::*;
use crate::schema::Migration;
use crate::test_support::at;

/// A migration of the tests that changes what was saved (the reason of every event): what a later
/// migration that fails must not leave behind.
pub(super) const CHANGES_SAVED: Definition = Definition {
    version: 1_001,
    name: "changes_saved_in_tests",
    steps: || Ok(changes_saved()),
};

/// The migration of the tests that fails: it makes a table that is there already.
pub(super) const FAILS: Definition = Definition {
    version: 1_002,
    name: "fails_in_tests",
    steps: || Ok(fails()),
};

/// A second migration of the tests that changes nothing that is read, for a gap in the numbers.
pub(super) const CHANGES_NOTHING: Definition = Definition {
    version: 1_003,
    name: "changes_nothing_in_tests",
    steps: || Ok(changes_nothing()),
};

/// A migration of the tests that adds a column to a table that has rows on every database.
const ADDS_A_COLUMN: Definition = Definition {
    version: 1_004,
    name: "adds_a_column_in_tests",
    steps: || Ok(adds_a_column()),
};

/// The column that [`ADDS_A_COLUMN`] adds, and what its rows hold.
const ADDED: (&str, i64) = ("added_in_tests", 7);

fn adds_a_column() -> Vec<Step> {
    vec![Step::Alter(
        Table::alter()
            .table(Migration::Table)
            .add_column(
                ColumnDef::new(ADDED.0)
                    .big_integer()
                    .not_null()
                    .default(ADDED.1),
            )
            .to_owned(),
    )]
}

fn changes_saved() -> Vec<Step> {
    vec![Step::Update(
        Query::update()
            .table(crate::schema::Event::Table)
            .value(crate::schema::Event::Reason, "changed by a migration")
            .to_owned(),
    )]
}

fn fails() -> Vec<Step> {
    vec![Step::Table(
        Table::create()
            .table(crate::schema::Event::Table)
            .col(ColumnDef::new(Alias::new("again")).integer())
            .to_owned(),
    )]
}

fn changes_nothing() -> Vec<Step> {
    vec![Step::Update(
        Query::update()
            .table(Migration::Table)
            .value(Migration::AppliedAt, Expr::col(Migration::AppliedAt))
            .to_owned(),
    )]
}

/// The program's migrations and `more`: a program of the tests.
pub(super) fn program_with(more: &[Definition]) -> Vec<Definition> {
    ALL.iter().chain(more).copied().collect()
}

/// By the number of the migration, not by place in the list: the numbers of other migrations that
/// are added later fall between these.
const APPLIED: [(i64, &str); 25] = [
    (
        1,
        "955f17699da59d0dbebd0aa84f15d41babff5bf3493ba3e72e422dfaf8d53de5",
    ),
    (
        2,
        "2f79f1fcf6ccadf282c92d37e1803b440c1759d098887112f96b5cbc24d2f30e",
    ),
    (
        3,
        "559268007329af29e9b173a8e836d1e5e5d924a70eb5a509147de6d2f1a54d2a",
    ),
    (
        4,
        "da7d77fae7b54c478965753e08448db6e9ff6bb7cc1910aa5acefeff4d15c990",
    ),
    (
        5,
        "197f6e67ca2b33794b484a19c5b8577eb97023cd759f34689ddd8fe3131fb9cd",
    ),
    (
        6,
        "888c571ed03837927111de0bc757b71c8608e08dff06c11631d94c6a292e8ed4",
    ),
    (
        7,
        "8fbd8b15ec9aed2d418484ea4ee883801c5aacc7e2cbc20e4c967852e6db8ab0",
    ),
    (
        8,
        "a994400ac493c6282be22dca5f4d6dd33dcd9e9556a80c648ac1322df0ff590e",
    ),
    (
        9,
        "c5dd6be187a9c42674b2bdfd05cf9d28eb88486bea90f96ec4d12b2a4f2fff07",
    ),
    (
        10,
        "d1579888290157b29550deda66ad28230d214174efffc6c0345a7d94edfdc10c",
    ),
    (
        11,
        "dcaa647639437b3e8751fee41009ecde93b5872c8064d39f2600bd992f7b559c",
    ),
    (
        12,
        "fffa0b40e2a8b74a36236e5d54896ec8d4a5078c82dcde3215f9ff610a4b6d2e",
    ),
    (
        13,
        "672ecd2ebb383bd7483263729b11f4f2f3e2695825b42b86bbaf22330b12a4bf",
    ),
    (
        14,
        "045061588034b6040764c6ba14cfd34631f165361100372b98f44a2812c6b790",
    ),
    (
        15,
        "16ed6f2372e8700c9a3158a53edbeb5e976ecf9737498802ee081c241ed286b2",
    ),
    (
        16,
        "b479b723a711237578a12f2cedcbce795c386d54a1a11430ffbb6ebb6193c9b7",
    ),
    (
        17,
        "d21f77afec1f2020ece56ef48d087d4f90e572a090a160a88488dac81164822a",
    ),
    (
        18,
        "c9688e8ee165a9f05d678b5d580e2ba23b46d619392a8342f9265fc31dfdefa7",
    ),
    (
        19,
        "f4b6ea4cb7a8bcd2247daefcc92413b74a89cff1eb45e5de62a697851f5eaedd",
    ),
    (
        20,
        "e1510d877cd996f9285d03a87bd8024feac32701a89fb0a9a8340785ac674ee6",
    ),
    (
        21,
        "d80ffbf5d3a0b8999ffadcf0dbf1a9fe63bd1d1628f7973ce02aabc7368f816d",
    ),
    (
        22,
        "b17ab3436cb24d81dcf609ca5ece9ade808ab32f0b8cbd03d00c3e4a2f650562",
    ),
    (
        23,
        "f2edf259cd592460880b36c715e5adca9047090d64da29cdc9d02f7c894a7522",
    ),
    (
        24,
        "3d545c9597c91786bb3d0fc0536f2508dcfb39e8de6c51cfaaa584e381255563",
    ),
    (
        25,
        "4d351f0a5579f265446e4f37450e38e11864a5fa715c3bda0b7442335b553d8e",
    ),
];

/// The checksum of every migration a database may have applied. If one fails after a rename in
/// the code, a migration now builds other statements than the ones databases applied before:
/// databases that applied it would refuse to start. Add a new migration instead of changing an
/// old one, and name the old tables and columns it uses in the migration itself.
#[test]
fn the_checksum_of_an_applied_migration_never_changes() {
    for (version, wanted) in APPLIED {
        let definition = ALL
            .iter()
            .find(|definition| definition.version == version)
            .unwrap();
        let checksum = definition.checksum().unwrap();
        assert_eq!(
            bb_core::hex::encode(checksum.as_bytes()),
            wanted,
            "the checksum of migration {version} changed",
        );
    }
}

#[tokio::test]
async fn migrations() -> TestResult {
    each_database("migrations", async |db| {
        let database = Database::connect(db.url()).await?;
        let versions: Vec<i64> = ALL.iter().map(|definition| definition.version).collect();
        assert_eq!(database.migrate(at(0)).await?, versions);
        assert_eq!(database.migrate(at(1)).await?, Vec::<i64>::new());
        let applied = database.applied_migrations().await?;
        assert_eq!(applied.len(), ALL.len());
        assert_eq!(applied[0].name.as_str(), "initial");
        assert_eq!(applied[1].name.as_str(), "sign_in");
        assert_eq!(applied[2].name.as_str(), "policy");
        assert_eq!(applied[3].name.as_str(), "settings");
        assert_eq!(applied[4].name.as_str(), "projects");
        assert_eq!(applied[5].name.as_str(), "access_keys");
        assert_eq!(applied[6].name.as_str(), "issues");
        for (record, definition) in applied.iter().zip(ALL) {
            assert_eq!(record.name.as_str(), definition.name);
            assert_eq!(record.applied_at, at(0));
            assert_eq!(record.checksum, definition.checksum()?);
        }
        // Every table of the schema exists and belongs to an entity.
        for table in crate::schema::tables() {
            let mut select = Query::select();
            select
                .expr(Expr::col(sea_query::Asterisk))
                .from(Alias::new(&table.name))
                .limit(1);
            database.fetch_all(&select).await?;
            assert!(!table.marks.fields().is_empty());
        }
        database.close().await;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn adr_0019_groups_and_roles_that_were_there_start_at_the_first_version() -> TestResult {
    each_database("migration_8_first_version", async |db| {
        use crate::schema::{GroupRow, RoleRow};
        use bb_core::version::FIRST_VERSION;
        let database = Database::connect(db.url()).await?;
        database.migrate_until(6, at(0)).await?;
        // A group and a role as the database held them before they had a version.
        let mut group = Query::insert();
        group
            .into_table(GroupRow::Table)
            .columns([GroupRow::Id, GroupRow::Name])
            .values([Expr::val(vec![1_u8; 16]), Expr::val("Old group")])?;
        database.execute(&group).await?;
        let mut role = Query::insert();
        role.into_table(RoleRow::Table)
            .columns([
                RoleRow::Id,
                RoleRow::Name,
                RoleRow::Position,
                RoleRow::TwoStep,
            ])
            .values([
                Expr::val(vec![2_u8; 16]),
                Expr::val("Old role"),
                Expr::val(0_i64),
                Expr::val(false),
            ])?;
        database.execute(&role).await?;
        database.migrate(at(1)).await?;
        let mut groups = Query::select();
        groups.column(GroupRow::Version).from(GroupRow::Table);
        let rows = database.fetch_all(&groups).await?;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get::<i64>(GroupRow::Version)?, FIRST_VERSION);
        let mut roles = Query::select();
        roles.column(RoleRow::Version).from(RoleRow::Table);
        let rows = database.fetch_all(&roles).await?;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get::<i64>(RoleRow::Version)?, FIRST_VERSION);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn priv_09_rows_of_the_history_that_were_there_get_their_shown_moment_and_a_hash()
-> TestResult {
    each_database("migration_44_shown_moments", async |db| {
        use crate::schema::HistoryEntryRow as History;
        /// The start of a date in UTC, in microseconds.
        fn start_of(day: &str) -> i64 {
            day.parse::<jiff::civil::Date>()
                .and_then(|day| day.to_zoned(jiff::tz::TimeZone::UTC))
                .map_or(0, |start| start.timestamp().as_microsecond())
        }
        let database = Database::connect(db.url()).await?;
        database.migrate_until(39, at(0)).await?;
        // Written at 2027-01-15 08:30 UTC. Rows of time entries whose date is not the day they were
        // written on, and one that names no date; and something that is no time entry.
        let written = 1_800_000_000_000_000 + 1_800_000_000;
        let booked = r#"[{"field":"issue","before":null,"after":"x"},{"field":"date","before":null,"after":"2027-01-10"}]"#;
        let moved = r#"[{"field":"date","before":"2027-01-10","after":"2027-01-09"},{"field":"minutes","before":30,"after":45}]"#;
        let deleted = r#"[{"field":"date","before":"2027-01-08","after":null}]"#;
        let garbled = r#"[{"field":"date","before":null,"after":"last Tuesday"}]"#;
        let rows = [
            (1_u8, "time_entry", "[]"),
            (2, "issue", "[]"),
            (3, "time_entry", booked),
            (4, "time_entry", moved),
            (5, "time_entry", deleted),
            (6, "time_entry", garbled),
        ];
        for (event, kind, changes) in rows {
            old_rows::old_history_row(&database, event, kind, written, changes).await?;
        }
        database.migrate(at(1)).await?;
        let mut select = Query::select();
        select
            .columns([History::Event, History::ShownAt, History::ShownHash])
            .from(History::Table);
        let found = database.fetch_all(&select).await?;
        assert_eq!(found.len(), rows.len());
        let expected = |event: u8| match event {
            // A time entry that names no date is shown on the day it was written on.
            // The same for a value that is no date.
            1 | 6 => start_of("2027-01-15"),
            // The date of the entry, the last one the changes say, also for a deletion.
            3 => start_of("2027-01-10"),
            4 => start_of("2027-01-09"),
            5 => start_of("2027-01-08"),
            _ => written,
        };
        let mut hashes = Vec::new();
        for row in &found {
            let event = row.get::<Vec<u8>>(History::Event)?[0];
            assert_eq!(row.get::<i64>(History::ShownAt)?, expected(event), "event {event}");
            let hash = row.get::<String>(History::ShownHash)?;
            assert_eq!(hash.len(), 32, "{hash}");
            hashes.push(hash);
        }
        hashes.sort();
        hashes.dedup();
        assert_eq!(hashes.len(), rows.len(), "every row has a hash of its own");
        Ok(())
    })
    .await
}

/// A pool may hold several connections while the schema changes on one of them, and each knows the
/// tables as it read them last. All of them must read a column the migration added: SQLite
/// otherwise takes the name of a column it does not know for a text (`SQLITE_DQS`).
#[tokio::test]
async fn a_connection_open_before_a_migration_reads_the_column_it_added() -> TestResult {
    /// Reads `column` of every row on `count` connections of the pool at once.
    async fn read_on(
        database: &Database,
        count: usize,
        column: &'static str,
    ) -> Result<Vec<crate::db::Row>, StoreError> {
        let mut select = Query::select();
        select.column(column).from(Migration::Table);
        let mut open = Vec::new();
        for _ in 0..count {
            open.push(database.begin_read().await?);
        }
        let mut rows = Vec::new();
        for transaction in &mut open {
            rows.extend(transaction.fetch_all(&select).await?);
        }
        for transaction in open {
            transaction.commit().await?;
        }
        Ok(rows)
    }
    each_database("a_connection_open_before_a_migration", async |db| {
        /// More than the statements of a migration use one after the other, so some stay stale.
        const CONNECTIONS: usize = 8;
        let database = Database::connect(db.url()).await?;
        let connections = database.most_connections().min(CONNECTIONS);
        database.migrate(at(0)).await?;
        read_on(&database, connections, "version").await?;
        let applied = database
            .migrate_list(&program_with(&[ADDS_A_COLUMN]), at(1))
            .await?;
        assert_eq!(applied, [ADDS_A_COLUMN.version]);
        let rows = read_on(&database, connections, ADDED.0).await?;
        assert_eq!(rows.len(), connections * (ALL.len() + 1));
        for row in rows {
            assert_eq!(row.get::<i64>(ADDED.0)?, ADDED.1);
        }
        Ok(())
    })
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_processes_migrating_at_once_apply_each_migration_once() -> TestResult {
    each_database("migrations_race", async |db| {
        // Each process has its own pool. They connect one after the other (switching a new
        // SQLite file to WAL mode is not something two processes can do at once) and then
        // migrate at the same moment.
        let mut databases = Vec::new();
        for _ in 0..4 {
            databases.push(Database::connect(db.url()).await?);
        }
        let mut tasks = Vec::new();
        for (number, database) in databases.into_iter().enumerate() {
            let number = i64::try_from(number).unwrap_or(0);
            tasks.push(tokio::spawn(async move {
                let done = database.migrate(at(number)).await?;
                database.close().await;
                Ok::<_, StoreError>(done)
            }));
        }
        let mut applied = 0;
        for task in tasks {
            applied += task.await??.len();
        }
        assert_eq!(
            applied,
            ALL.len(),
            "each migration was applied by exactly one process"
        );
        Ok(())
    })
    .await
}

/// A program that found the database busy waits on while another one applies migrations, however
/// long they take together, and gives up once the other one no longer gets on.
#[tokio::test]
async fn a_program_waits_only_while_another_goes_on_migrating() {
    /// How often the lock was asked for, and what came of it, when the caller saw `known`
    /// migrations last, the migrations recorded at each reading are `recorded` (before the first
    /// try only when nothing is known) and the lock is free after `busy` busy answers.
    async fn asked(busy: usize, known: Option<usize>, recorded: &[usize]) -> (usize, bool) {
        let tries = std::cell::Cell::new(0);
        let reads = std::cell::Cell::new(0);
        let begun = while_others_migrate(
            || {
                tries.set(tries.get() + 1);
                std::future::ready(if tries.get() <= busy {
                    Err(StoreError::Busy)
                } else {
                    Ok(())
                })
            },
            || {
                reads.set(reads.get() + 1);
                std::future::ready(recorded[reads.get() - 1])
            },
            known,
        )
        .await;
        assert_eq!(reads.get(), recorded.len(), "every reading and no other");
        (tries.get(), begun.is_ok())
    }
    assert_eq!(
        asked(0, None, &[5]).await,
        (1, true),
        "nobody else migrates"
    );
    assert_eq!(
        asked(3, None, &[5, 6, 9, 10]).await,
        (4, true),
        "the other goes on"
    );
    assert_eq!(
        asked(9, None, &[5, 6, 6]).await,
        (2, false),
        "the other stopped"
    );
    assert_eq!(
        asked(9, None, &[5, 5]).await,
        (1, false),
        "the other had stalled"
    );
    assert_eq!(
        asked(9, None, &[0, 0]).await,
        (1, false),
        "no migration was applied"
    );
    assert_eq!(
        asked(0, Some(5), &[]).await,
        (1, true),
        "a quiet database is not read"
    );
    assert_eq!(
        asked(9, Some(5), &[5]).await,
        (1, false),
        "the other stalled after what the caller saw"
    );
    assert_eq!(
        asked(2, Some(5), &[6, 7]).await,
        (3, true),
        "the other goes on after what the caller saw"
    );
}

#[tokio::test]
async fn the_schema_state_is_older_current_or_newer_than_the_program() -> TestResult {
    each_database("the_schema_state", async |db| {
        let database = Database::connect(db.url()).await?;
        database.migrate_until(latest_version() - 1, at(0)).await?;
        assert_eq!(database.schema_state().await?, SchemaState::Older);
        database.migrate(at(1)).await?;
        assert_eq!(database.schema_state().await?, SchemaState::Current);
        database.record_newer_migration(at(2)).await?;
        assert_eq!(database.schema_state().await?, SchemaState::Newer);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn bad_example_a_newer_schema_is_refused() -> TestResult {
    each_database("bad_example_a_newer_schema_is_refused", async |db| {
        let database = Database::connect(db.url()).await?;
        database.migrate(at(0)).await?;
        let mut insert = Query::insert();
        insert
            .into_table(Migration::Table)
            .columns([
                Migration::Version,
                Migration::Name,
                Migration::Checksum,
                Migration::AppliedAt,
            ])
            .values([
                Expr::val(99_i64),
                Expr::val("from-the-future"),
                Expr::val(vec![0_u8; 32]),
                Expr::val(0_i64),
            ])?;
        database.execute(&insert).await?;
        let error = database.migrate(at(1)).await.unwrap_err();
        assert!(
            matches!(
                error,
                StoreError::SchemaTooNew {
                    found: 99,
                    known
                } if known == latest_version()
            ),
            "{error}"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn bad_example_a_renamed_or_changed_migration_is_refused() -> TestResult {
    each_database("bad_example_a_renamed_migration_is_refused", async |db| {
        let database = Database::connect(db.url()).await?;
        database.migrate(at(0)).await?;
        for (column, value) in [
            (Migration::Name, sea_query::Value::from("other")),
            (Migration::Checksum, sea_query::Value::from(vec![1_u8; 32])),
        ] {
            let mut update = Query::update();
            update
                .table(Migration::Table)
                .value(column, value)
                .and_where(Expr::col(Migration::Version).eq(1_i64));
            database.execute(&update).await?;
            let error = database.migrate(at(1)).await.unwrap_err();
            assert!(
                matches!(error, StoreError::MigrationMismatch { version: 1 }),
                "{error}"
            );
            // Put the record right for the next round.
            let mut restore = Query::update();
            restore
                .table(Migration::Table)
                .value(Migration::Name, "initial")
                .value(Migration::Checksum, ALL[0].checksum()?.as_bytes().to_vec())
                .and_where(Expr::col(Migration::Version).eq(1_i64));
            database.execute(&restore).await?;
        }
        assert!(database.migrate(at(2)).await?.is_empty());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn a_number_the_program_does_not_have_is_not_taken_for_granted() -> TestResult {
    each_database("migrations_unknown_number", async |db| {
        let database = Database::connect(db.url()).await?;
        database.migrate(at(0)).await?;
        let mut update = Query::update();
        update
            .table(Migration::Table)
            .value(Migration::Version, 0_i64)
            .and_where(Expr::col(Migration::Version).eq(4_i64));
        database.execute(&update).await?;
        let error = database.migrate(at(1)).await.unwrap_err();
        assert!(
            matches!(error, StoreError::MigrationMismatch { version: 0 }),
            "{error}"
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn sqlite_runs_in_wal_mode_with_foreign_keys_and_full_sync() -> TestResult {
    each_database("sqlite_runs_in_wal_mode_with_foreign_keys", async |db| {
        if db.sqlite_pool().is_some() {
            let database = Database::connect(db.url()).await?;
            assert_eq!(database.dialect(), crate::Dialect::Sqlite);
            assert_eq!(database.sqlite_pragmas().await?, ("wal".to_owned(), 1, 2));
        }
        Ok(())
    })
    .await
}

/// A database where nobody else migrates reads the record of the migrations once for each
/// migration, inside its transaction, and once more when nothing is left; SQLite reads it once more
/// before the first try (the count a busy answer is compared with), and PostgreSQL, which never
/// answers busy, not at all (`while_others_migrate`).
#[cfg(feature = "testing")]
#[tokio::test]
async fn a_quiet_migration_reads_the_record_once_for_each_migration() -> TestResult {
    each_database("a_quiet_migration_reads_the_record", async |db| {
        let database = Database::connect(db.url()).await?;
        let dialect = database.dialect();
        let read = crate::db::Statement::Select(&record::applied_query())
            .build(dialect)
            .0;
        database.capture_statements();
        let applied = database.migrate(at(0)).await?;
        let (_, texts) = database.take_statements();
        let reads = texts.iter().filter(|text| **text == read).count();
        let before_the_first = usize::from(dialect == crate::Dialect::Sqlite);
        assert_eq!(reads, applied.len() + 1 + before_the_first, "{dialect:?}");
        Ok(())
    })
    .await
}

/// Built with `SQLITE_DQS=0` (`.cargo/config.toml`), a connection that knew a table before a
/// migration reads it again instead of taking the name of a new column for a text.
#[tokio::test]
async fn sqlite_is_built_without_texts_in_double_quotes() -> TestResult {
    each_database(
        "sqlite_is_built_without_texts_in_double_quotes",
        async |db| {
            if db.sqlite_pool().is_some() {
                let database = Database::connect(db.url()).await?;
                let options = database.sqlite_compile_options().await?;
                assert!(
                    options.iter().any(|option| option == "DQS=0"),
                    "{options:?}"
                );
            }
            Ok(())
        },
    )
    .await
}

/// The number that tools compare their index marker with is the migration that changed the rule.
#[test]
fn the_rule_migration_of_the_text_index_is_a_migration_that_exists() {
    let definition = ALL
        .iter()
        .find(|definition| definition.version == bb_core::text_index::RULE_MIGRATION)
        .unwrap();
    assert_eq!(definition.name, "document_texts");
}
