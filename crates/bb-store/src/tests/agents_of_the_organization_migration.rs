//! Migration 87 on both databases: the agents, keys, permissions and projects that were there stay
//! as they were, and the organization can be responsible for an agent afterwards.

use bb_app::agents::AgentStore as _;
use bb_app::auth::AccessKeyStore as _;
use bb_app::ports::ChangeStore;
use bb_core::agent::{Agent, AgentOwner, AgentState};
use bb_core::id::{AccessKeyId, AgentId, ProjectId, UserId};
use bb_testing::{TestResult, each_database};
use jiff::Timestamp;
use sea_query::{Expr, IntoIden as _};

use crate::auth::AuthStorage;
use crate::db::{Database, StoredId as _};
use crate::migrations::old_rows::insert;
use crate::schema::{AccessKeyPermissionRow, AccessKeyProjectRow, AccessKeyRow, AgentRow};
use crate::test_support::{at, event, fixture, ids, insert_old_person, insert_old_project};

const VERSION: i64 = 87;

/// An agent of `person` as the program before the migration wrote it.
async fn old_agent(database: &Database, id: AgentId, person: UserId) -> TestResult {
    insert(
        database,
        AgentRow::Table,
        [
            AgentRow::Id.into_iden(),
            AgentRow::Person.into_iden(),
            AgentRow::Name.into_iden(),
            AgentRow::State.into_iden(),
            AgentRow::ChangesAMinute.into_iden(),
            AgentRow::IssuesAtOnce.into_iden(),
            AgentRow::AttemptsOnOneIssue.into_iden(),
            AgentRow::OfferedTo.into_iden(),
            AgentRow::MadeBy.into_iden(),
            AgentRow::MadeAt.into_iden(),
            AgentRow::Version.into_iden(),
            AgentRow::PausedFor.into_iden(),
            AgentRow::MayHandOver.into_iden(),
            AgentRow::MayUndo.into_iden(),
        ],
        [
            Expr::val(id.stored()),
            Expr::val(person.stored()),
            Expr::val("Fixer"),
            Expr::val("paused"),
            Expr::val(60_i64),
            Expr::val(5_i64),
            Expr::val(3_i64),
            Expr::val(person.stored()),
            Expr::val(person.stored()),
            Expr::val(7_i64),
            Expr::val(4_i64),
            Expr::val("issues-at-once"),
            Expr::val(true),
            Expr::val(false),
        ],
    )
    .await
}

/// A key of the agent with one permission and one project, as the program before wrote it.
async fn old_key(
    database: &Database,
    key: AccessKeyId,
    (owner, agent, project): (UserId, AgentId, ProjectId),
) -> TestResult {
    insert(
        database,
        AccessKeyRow::Table,
        [
            AccessKeyRow::Id.into_iden(),
            AccessKeyRow::Owner.into_iden(),
            AccessKeyRow::Name.into_iden(),
            AccessKeyRow::Prefix.into_iden(),
            AccessKeyRow::SecretHash.into_iden(),
            AccessKeyRow::Choice.into_iden(),
            AccessKeyRow::CreatedAt.into_iden(),
            AccessKeyRow::ExpiresAt.into_iden(),
            AccessKeyRow::LastUsedAt.into_iden(),
            AccessKeyRow::Agent.into_iden(),
        ],
        [
            Expr::val(key.stored()),
            Expr::val(owner.stored()),
            Expr::val("Build server"),
            Expr::val("abcdefgh"),
            Expr::val(vec![3_u8; 32]),
            Expr::val("permissions"),
            Expr::val(1_i64),
            Expr::val(9_i64),
            Expr::val(5_i64),
            Expr::val(agent.stored()),
        ],
    )
    .await?;
    insert(
        database,
        AccessKeyPermissionRow::Table,
        [
            AccessKeyPermissionRow::Key.into_iden(),
            AccessKeyPermissionRow::Permission.into_iden(),
        ],
        [Expr::val(key.stored()), Expr::val("comment")],
    )
    .await?;
    insert(
        database,
        AccessKeyProjectRow::Table,
        [
            AccessKeyProjectRow::Key.into_iden(),
            AccessKeyProjectRow::Project.into_iden(),
        ],
        [Expr::val(key.stored()), Expr::val(project.stored())],
    )
    .await
}

#[tokio::test]
async fn auth_08_agents_and_keys_that_were_there_stay_and_a_person_may_be_missing() -> TestResult {
    each_database("m0087_agents_of_the_organization", async |db| {
        let database = Database::connect(db.url()).await?;
        database.migrate_until(VERSION - 1, at(0)).await?;
        let ada = UserId::from_random([1; 16]);
        let project = ProjectId::from_parts(Timestamp::UNIX_EPOCH, [3; 10])?;
        let fixer = AgentId::from_random([5; 16]);
        let key = AccessKeyId::from_random([6; 16]);
        insert_old_person(&database, ada.stored()).await?;
        insert_old_project(&database, project.stored()).await?;
        old_agent(&database, fixer, ada).await?;
        old_key(&database, key, (ada, fixer, project)).await?;

        drop(database);
        // Opening the store of today migrates the rest.
        let fixture = fixture(db).await?;
        let storage = fixture.storage.clone();
        let kept = storage.agent(fixer).await?.ok_or("the agent is gone")?;
        assert_eq!(kept.owner(), AgentOwner::Person(ada));
        assert_eq!((kept.state, kept.version), (AgentState::Paused, 4));
        assert_eq!((kept.may_hand_over, kept.may_undo), (true, false));
        assert_eq!((kept.offered_to, kept.made_by), (Some(ada), ada));
        assert_eq!(
            (&kept.purpose, kept.role, kept.changed_by),
            (&None, None, None)
        );
        let keys = storage.keys_of_agent(fixer).await?;
        assert_eq!(keys.len(), 1, "its key is still there");
        assert_eq!((keys[0].key.id, keys[0].key.owner), (key, ada));
        assert_eq!(keys[0].projects, [project], "with its project");
        assert!(storage.access_key(key).await?.is_some());

        // The organization can be responsible now, and no two of its agents share a name.
        let mut source = ids();
        let importer = Agent {
            id: AgentId::from_random([8; 16]),
            person: None,
            offered_to: None,
            ..kept
        };
        let twin = Agent {
            id: AgentId::from_random([9; 16]),
            ..importer.clone()
        };
        let first = importer.clone();
        ChangeStore::record_change(&storage, &event(&mut source, 1), move |tx| {
            Box::pin(async move { AuthStorage::insert_agent(tx, &first).await })
        })
        .await?;
        let refused = ChangeStore::record_change(&storage, &event(&mut source, 2), move |tx| {
            Box::pin(async move { AuthStorage::insert_agent(tx, &twin).await })
        })
        .await;
        assert!(
            refused.is_err(),
            "two agents of the organization with one name"
        );
        let made = storage.agent(importer.id).await?.ok_or("not stored")?;
        assert_eq!(made.owner(), AgentOwner::Organization);
        Ok(())
    })
    .await
}
