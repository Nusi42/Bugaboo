//! Database adapter: schema, migrations, repositories and the search compiler (ADR-0003).
//!
//! `bb-store` is the only crate that talks to a database. Schema and queries are written once with
//! the query builder and run on SQLite and PostgreSQL. Domain data is written only through
//! [`Database::record_change`], which appends the event and the outbox entry in the same
//! transaction (ADR-0007).

#![forbid(unsafe_code)]

mod access_keys;
mod agent_requests;
mod agent_work;
mod agents;
mod ai;
mod ai_tools;
mod anchor;
mod auth;
pub mod backup;
mod chain;
mod changes;
mod comments;
mod corrections;
mod dashboards;
mod data_exports;
#[cfg(feature = "dataset")]
mod dataset;
mod db;
mod document_links;
mod document_restrictions;
mod document_search;
mod document_sight;
mod documents;
mod editing;
mod envelope;
mod error;
mod events;
mod fields;
mod file_checks;
mod files;
mod follow;
mod handles;
mod history;
mod issues;
mod jobs;
mod keeping;
mod keys;
mod layout;
mod layouts;
mod like;
mod locks;
mod many_changes;
mod migrations;
mod notifications;
mod oauth;
mod offers;
mod paging;
mod person_data;
mod pins;
mod plan;
mod policy;
mod projects;
mod recently_opened;
mod relation_map;
mod relations;
mod releases;
mod rows;
mod runs;
mod saved_searches;
mod schema;
mod search;
mod search_mail;
mod secrets;
mod security_log;
mod settings;
mod sight;
mod tags;
#[cfg(test)]
mod test_rows;
#[cfg(feature = "testing")]
mod testing;
pub mod text_index;
mod text_marks;
mod themes;
mod time;
mod walk_index;
mod work_times;
mod workflows;
mod working_hours;

pub use anchor::LogSeal;
pub use auth::AuthStorage;
pub use chain::{BreakReason, Verification};
#[cfg(any(test, feature = "testing"))]
pub use db::UpkeepForTests;
pub use db::{
    Database, Dialect, ServerHold, Transaction, certificate_unchecked, with_checked_certificate,
};
#[cfg(any(test, feature = "testing"))]
pub use documents::StoredDocument;
pub use error::{SecretProblem, SettingProblem, StoreError};
pub use jobs::{NewJob, backoff};
pub use keys::{
    KEY_BACKUP_FILES, KEYS_OF_BACKUPS_FILE, KeyRing, MASTER_KEY_FILE, MasterKey, NoBackupRunning,
    OpenMode, SigningKey,
};
pub use layout::{DATABASE_FILE, KEYS_FOLDER, LOGS_FOLDER, SECURITY_LOG_ANCHOR_FILE};
pub use migrations::{Due, SchemaState, Upgrade, UpgradeError, known_migrations, latest_version};
pub use schema::{StoredTable, tables};
pub use security_log::NewSecurityLogEntry;
#[cfg(feature = "testing")]
pub use settings::M3Setting;
pub use settings::{Scopes, SettingChange, StoredValue};
#[cfg(feature = "testing")]
pub use testing::M1Person;

/// Helpers for the tests of this crate: they run on both databases through the harness.
#[cfg(test)]
mod test_support {
    use std::sync::Arc;

    use bb_core::event::{Actor, Channel, DomainEvent, EntityKind, EntityRef, FieldChange};
    use bb_core::id::{EntityId, EventId, IdSource, SequentialIds, UserId};
    use bb_core::person::Person;
    use bb_testing::TestDatabase;
    use jiff::Timestamp;

    use bb_app::access::PolicyStore as _;
    use bb_app::issues::IssueStore as _;
    use bb_app::ports::ChangeStore;
    use bb_core::id::{IssueId, IssueTypeId, ProjectId};
    use bb_core::issue::{Issue, IssueIcon, IssueType, Priority};
    use bb_core::project::{Project, ShortName};
    use bb_core::readable_id::IssueCode;
    use bb_core::version::FIRST_VERSION;
    use bb_core::workflow::starter;

    use bb_app::fields::Definition;
    use bb_core::id::{ChoiceId, FieldId};
    use bb_core::own_fields::{
        ChoiceColor, FieldChoice, FieldFor, FieldType, Look, OwnField, Rules, Scope,
    };

    use crate::{AuthStorage, Database, LogSeal};

    /// A moment `seconds` after 2026-01-01.
    pub(crate) fn at(seconds: i64) -> Timestamp {
        Timestamp::from_second(1_767_225_600 + seconds).unwrap()
    }

    /// A row of an issue type, written the way the program wrote it before issue types had a project
    /// (the columns of migration 7): what a test of a migration starts from.
    #[cfg(test)]
    pub(crate) async fn insert_old_issue_type(
        database: &Database,
        id: IssueTypeId,
        name: &str,
    ) -> Result<(), crate::StoreError> {
        use crate::db::StoredId as _;
        use crate::schema::IssueTypeRow;
        use sea_query::{Expr, Query};

        let mut insert = Query::insert();
        insert
            .into_table(IssueTypeRow::Table)
            .columns([
                IssueTypeRow::Id,
                IssueTypeRow::Name,
                IssueTypeRow::Icon,
                IssueTypeRow::Position,
                IssueTypeRow::Version,
            ])
            .values([
                Expr::val(id.stored()),
                Expr::val(name),
                Expr::val("square-check"),
                Expr::val(0_i64),
                Expr::val(1_i64),
            ])
            .map_err(|_| crate::StoreError::Corrupt("an issue type"))?;
        database.execute(&insert).await.map(|_| ())
    }

    /// A project, written with the columns of migration 5: what a test of a migration that touches
    /// issues starts from. The ID is as stored.
    #[cfg(test)]
    pub(crate) async fn insert_old_project(
        database: &Database,
        project: Vec<u8>,
    ) -> Result<(), crate::StoreError> {
        use crate::schema::ProjectRow;
        use sea_query::{Expr, Query};

        let mut made = Query::insert();
        made.into_table(ProjectRow::Table)
            .columns([
                ProjectRow::Id,
                ProjectRow::ShortName,
                ProjectRow::Name,
                ProjectRow::Version,
            ])
            .values([
                Expr::val(project),
                Expr::val("ACME"),
                Expr::val("Acme"),
                Expr::val(1_i64),
            ])
            .map_err(|_| crate::StoreError::Corrupt("an old project"))?;
        database.execute(&made).await.map(|_| ())
    }

    /// An issue of a project with this code, written with the columns of migration 7 (reported by
    /// a made-up person): a test of a migration writes its issues the way the program before it
    /// did, so the program of today never writes into an older table. The IDs are as stored.
    #[cfg(test)]
    pub(crate) async fn insert_old_issue(
        database: &Database,
        (project, issue): (Vec<u8>, Vec<u8>),
        issue_type: IssueTypeId,
        code: &str,
    ) -> Result<(), crate::StoreError> {
        use crate::db::StoredId as _;
        use crate::schema::IssueRow;
        use sea_query::{Expr, Query};

        let mut made = Query::insert();
        made.into_table(IssueRow::Table)
            .columns([
                IssueRow::Id,
                IssueRow::Project,
                IssueRow::IssueType,
                IssueRow::Code,
                IssueRow::Title,
                IssueRow::Description,
                IssueRow::Status,
                IssueRow::Priority,
                IssueRow::ReportedBy,
                IssueRow::CreatedAt,
                IssueRow::UpdatedAt,
                IssueRow::Version,
            ])
            .values([
                Expr::val(issue),
                Expr::val(project),
                Expr::val(issue_type.stored()),
                Expr::val(code),
                Expr::val("An issue"),
                Expr::val(""),
                Expr::val("open"),
                Expr::val("normal"),
                Expr::val(UserId::generate(&mut SequentialIds::default()).stored()),
                Expr::val(1_i64),
                Expr::val(1_i64),
                Expr::val(1_i64),
            ])
            .map_err(|_| crate::StoreError::Corrupt("an old issue"))?;
        database.execute(&made).await.map(|_| ())
    }

    /// One issue of the type *Task* in the project ACME, written with the rows of
    /// [`insert_old_issue_type`], [`insert_old_project`] and [`insert_old_issue`]: what a test of a
    /// migration that needs only one issue starts from.
    #[cfg(test)]
    pub(crate) async fn insert_old_task(
        database: &Database,
    ) -> Result<IssueId, bb_testing::Failure> {
        use crate::db::StoredId as _;
        use jiff::Timestamp;

        let issue_type = IssueTypeId::from_parts(Timestamp::UNIX_EPOCH, [2; 10])?;
        insert_old_issue_type(database, issue_type, "Task").await?;
        let project = ProjectId::from_parts(Timestamp::UNIX_EPOCH, [3; 10])?;
        insert_old_project(database, project.stored()).await?;
        let issue = IssueId::from_parts(Timestamp::UNIX_EPOCH, [4; 10])?;
        insert_old_issue(
            database,
            (project.stored(), issue.stored()),
            issue_type,
            "1",
        )
        .await?;
        Ok(issue)
    }

    /// A saved search written the way migration 24 made the row, with the `spacing` that migration
    /// 30 takes away: what a test of either migration starts from. The IDs are as stored.
    #[cfg(test)]
    pub(crate) async fn insert_old_saved_search(
        database: &Database,
        (id, maker): (Vec<u8>, Vec<u8>),
        spacing: &str,
    ) -> Result<(), crate::StoreError> {
        use crate::schema::{Retired, SavedSearchRow};
        use sea_query::{Expr, IntoIden as _, Query};

        let mut insert = Query::insert();
        insert
            .into_table(SavedSearchRow::Table)
            .columns([
                SavedSearchRow::Id.into_iden(),
                SavedSearchRow::Name.into_iden(),
                SavedSearchRow::Text.into_iden(),
                SavedSearchRow::Maker.into_iden(),
                SavedSearchRow::View.into_iden(),
                Retired::Spacing.into_iden(),
                SavedSearchRow::CreatedAt.into_iden(),
                SavedSearchRow::UpdatedAt.into_iden(),
                SavedSearchRow::Version.into_iden(),
            ])
            .values([
                Expr::val(id),
                Expr::val("Open bugs"),
                Expr::val("status is open"),
                Expr::val(maker),
                Expr::val("list"),
                Expr::val(spacing),
                Expr::val(1_i64),
                Expr::val(1_i64),
                Expr::val(1_i64),
            ])
            .map_err(|_| crate::StoreError::Corrupt("a saved search"))?;
        database.execute(&insert).await.map(|_| ())
    }

    /// A person written the way the first migrations knew them (id, name, e-mail, creation): what
    /// a test of a migration that touches a person's own rows starts from.
    #[cfg(test)]
    pub(crate) async fn insert_old_person(
        database: &Database,
        id: Vec<u8>,
    ) -> Result<(), crate::StoreError> {
        use crate::schema::PersonRow;
        use sea_query::{Expr, Query};

        let mut insert = Query::insert();
        insert
            .into_table(PersonRow::Table)
            .columns([
                PersonRow::Id,
                PersonRow::DisplayName,
                PersonRow::Email,
                PersonRow::CreatedAt,
            ])
            .values([
                Expr::val(id),
                Expr::val("Ada"),
                Expr::val("ada@example.test"),
                Expr::val(1_i64),
            ])
            .map_err(|_| crate::StoreError::Corrupt("a person"))?;
        database.execute(&insert).await.map(|_| ())
    }

    /// A predictable ID source for the test.
    pub(crate) fn ids() -> SequentialIds {
        SequentialIds::default()
    }

    /// A new private saved search *Open bugs* of `maker`, shown as a list with the starting options
    /// of every view, made at second 1.
    pub(crate) fn open_bugs(
        source: &mut impl IdSource,
        maker: UserId,
    ) -> Result<bb_core::saved_search::SavedSearch, bb_core::id::IdError> {
        use bb_core::saved_search::{
            BoardOptions, CalendarOptions, MapOptions, SavedSearch, TimelineOptions, ViewKind,
        };
        Ok(SavedSearch {
            id: bb_core::id::SavedSearchId::generate(source)?,
            name: "Open bugs".to_owned(),
            text: "status is open".to_owned(),
            maker,
            view: ViewKind::List,
            group_by: None,
            timeline: TimelineOptions::default(),
            board: BoardOptions::default(),
            calendar: CalendarOptions::default(),
            map: MapOptions::default(),
            created_at: at(1),
            updated_at: at(1),
            deleted_at: None,
            version: FIRST_VERSION,
        })
    }

    /// An event about a new record of the kind `issue`, made by a person, at `seconds`.
    pub(crate) fn event(ids: &mut impl IdSource, seconds: i64) -> DomainEvent {
        let person = UserId::generate(ids);
        DomainEvent {
            id: EventId::generate(ids).unwrap(),
            time: at(seconds),
            actor: Actor::Person(person),
            channel: Channel::Api,
            entity: EntityRef {
                kind: EntityKind::new("issue").unwrap(),
                id: EntityId::from(EventId::generate(ids).unwrap()),
            },
            changes: vec![FieldChange {
                field: "title".to_owned(),
                before: None,
                after: Some(serde_json::json!("Printer jams")),
            }],
            reason: Some("Reported".to_owned()),
            run: None,
        }
    }

    /// A person for the tests, with the e-mail address.
    pub(crate) fn person(ids: &mut impl IdSource, email: &str) -> Person {
        Person {
            id: UserId::generate(ids),
            display_name: "Test Person".to_owned(),
            email: email.to_owned(),
            created_at: at(0),
        }
    }

    pub(crate) fn issue(
        source: &mut impl IdSource,
        project: ProjectId,
        issue_type: IssueTypeId,
        number: i64,
    ) -> Issue {
        Issue {
            id: IssueId::generate(source).unwrap(),
            project,
            issue_type,
            code: IssueCode::counting(number),
            title: format!("Issue {number}"),
            description: String::new(),
            status: starter::open(),
            priority: Priority::Normal,
            start_date: None,
            due_date: None,
            estimated_time: None,
            time_left: None,
            planned_for_release: None,
            reported_by: UserId::generate(source),
            created_at: at(1),
            updated_at: at(1),
            closed_at: None,
            deleted_at: None,
            version: FIRST_VERSION,
        }
    }

    /// An own field of this type for the tests, with three choices when the type has choices.
    pub(crate) fn definition(
        source: &mut impl IdSource,
        kind: FieldType,
        position: i64,
    ) -> Definition {
        let id = FieldId::generate(source).unwrap();
        let choices = if kind.has_choices() {
            ["Minor", "Major", "Critical"]
                .iter()
                .zip(0_i64..)
                .map(|(name, at)| FieldChoice {
                    id: ChoiceId::generate(source).unwrap(),
                    field: id,
                    name: (*name).to_owned(),
                    number: None,
                    color: ChoiceColor::nth(usize::try_from(at).unwrap()),
                    icon: None,
                    position: at,
                    retired_at: None,
                })
                .collect()
        } else {
            Vec::new()
        };
        Definition {
            field: OwnField {
                id,
                name: format!("Field {position}"),
                help: String::new(),
                kind,
                applies_to: FieldFor::Issues,
                rules: Rules::default(),
                default_value: String::new(),
                look: Look::starting(kind),
                never_to_assistant: false,
                position,
                retired_at: None,
                version: FIRST_VERSION,
            },
            scope: Scope::default(),
            choices,
        }
    }

    /// A project, a type and the issues the tests put tags and labels on.
    /// Removes `person` as the replay of a restore does (no switch-off first), with `comments`,
    /// at `at(100)`.
    pub(crate) async fn removed(
        storage: &AuthStorage,
        source: &mut impl IdSource,
        person: UserId,
        comments: bb_core::settings::privacy::RemovedTexts,
    ) -> Result<
        bb_app::privacy::removal::Removal<bb_core::settings::Layers>,
        Box<dyn std::error::Error + Send + Sync>,
    > {
        use bb_app::privacy::removal::{prepare_removal, remove_in};
        let removal = prepare_removal(
            storage,
            source,
            person,
            at(100),
            Some(comments),
            bb_app::privacy::replay::Asked::ByReplay,
        )
        .await
        .map_err(|failure| format!("{failure:?}"))?;
        let change = Arc::new(removal);
        let running = Arc::clone(&change);
        ChangeStore::record_change(storage, &event(source, 100), move |tx| {
            Box::pin(async move { remove_in::<AuthStorage, _>(tx, &running).await.map(|_| ()) })
        })
        .await?;
        Arc::try_unwrap(change).map_err(|_| "the removal is still in use".into())
    }

    pub(crate) struct World {
        pub(crate) project: ProjectId,
        pub(crate) issues: Vec<Issue>,
        pub(crate) person: UserId,
    }

    pub(crate) async fn world(
        storage: &AuthStorage,
        source: &mut impl IdSource,
        count: i64,
    ) -> World {
        let project = ProjectId::generate(source).unwrap();
        let issue_type = IssueTypeId::generate(source).unwrap();
        let issues: Vec<Issue> = (1..=count)
            .map(|number| issue(source, project, issue_type, number))
            .collect();
        let (row, kind, rows) = (
            Project {
                id: project,
                parent: None,
                short_name: ShortName::new("ACME").unwrap(),
                name: "Acme".to_owned(),
                version: FIRST_VERSION,
            },
            IssueType {
                project: None,
                id: issue_type,
                name: "Bug".to_owned(),
                icon: IssueIcon::Bug,
                position: 0,
                retired_at: None,
                version: FIRST_VERSION,
            },
            issues.clone(),
        );
        ChangeStore::record_change(storage, &event(source, 5), move |tx| {
            Box::pin(async move {
                AuthStorage::insert_project(tx, &row).await?;
                AuthStorage::insert_issue_type(tx, &kind).await?;
                for issue in &rows {
                    AuthStorage::insert_issue(tx, issue, &[]).await?;
                }
                Ok(())
            })
        })
        .await
        .unwrap();
        World {
            project,
            issues,
            person: UserId::generate(source),
        }
    }

    /// The storage of the sign-in data on a database of the test, with its keys and its log seal
    /// in a folder that goes away with it.
    pub(crate) struct Fixture {
        pub(crate) storage: AuthStorage,
        _folder: tempfile::TempDir,
    }

    pub(crate) async fn fixture(
        db: &TestDatabase,
    ) -> Result<Fixture, Box<dyn std::error::Error + Send + Sync>> {
        let database = open(db).await?;
        let folder = tempfile::tempdir()?;
        std::fs::create_dir_all(folder.path().join("logs"))?;
        let keys = Arc::new(database.open_keys(&folder.path().join("keys")).await?);
        let seal = LogSeal::new(&keys, folder.path().join("logs").join("head.log"));
        Ok(Fixture {
            storage: AuthStorage::new(database, keys, seal),
            _folder: folder,
        })
    }

    /// Opens the database of the test through the real `connect` and migrates it.
    pub(crate) async fn open(
        db: &TestDatabase,
    ) -> Result<Database, Box<dyn std::error::Error + Send + Sync>> {
        let database = Database::connect(db.url()).await?;
        database.migrate(at(0)).await?;
        Ok(database)
    }
}
