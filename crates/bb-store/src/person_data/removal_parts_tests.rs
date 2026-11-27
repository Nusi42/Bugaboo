//! The parts of the records a removal deletes by link, on both databases (PRIV-04, ADR-0044,
//! decision 6): the permissions and projects of the person's access keys and the projects, codes and
//! tokens of their connected apps go with them, through the modules that delete the keys and the
//! grants, in the steps the change of a removal takes; another person's keep theirs.

use bb_app::auth::{
    AccessKeyRecord, AccessKeyStore as _, AccountStore as _, GrantRecord, OAuthStore as _,
};
use bb_app::ports::{BoxFuture, ChangeStore};
use bb_app::privacy::removal::RemovalStore as _;
use bb_core::access_key::{AccessKey, KeyChoice};
use bb_core::id::{AccessKeyId, GrantId, IdSource, OAuthClientId, ProjectId, UserId};
use bb_core::oauth::{OAuthClient, OAuthCode, OAuthGrant, OAuthToken, TokenKind};
use bb_core::removal::deleted_kinds;
use bb_core::security_log::Digest;
use bb_policy::Permission;
use bb_testing::{Failure, TestResult, each_database};
use sea_query::{Expr, ExprTrait as _, IntoColumnRef, IntoTableRef, Query};

use crate::AuthStorage;
use crate::db::{StoredId as _, Transaction};
use crate::error::StoreError;
use crate::schema::{
    AccessKeyPermissionRow, AccessKeyProjectRow, Computed, OAuthCodeRow, OAuthGrantProjectRow,
    OAuthTokenRow,
};
use crate::test_support::{at, event, fixture, ids, person, world};

/// Runs `write` as a change with its event, the way a use case does.
async fn change<T: Send>(
    storage: &AuthStorage,
    source: &mut impl IdSource,
    write: impl for<'t> FnOnce(&'t mut Transaction) -> BoxFuture<'t, Result<T, StoreError>> + Send,
) -> Result<T, StoreError> {
    ChangeStore::record_change(storage, &event(source, 5), write).await
}

/// A person with an access key and a connected app, each limited to `project` and with every
/// kind of part: the IDs of the key and of the grant.
async fn with_key_and_app(
    storage: &AuthStorage,
    source: &mut impl IdSource,
    (email, tag): (&str, u8),
    (project, app): (ProjectId, OAuthClientId),
) -> Result<(UserId, AccessKeyId, GrantId), Failure> {
    let owner = person(source, email);
    let id = owner.id;
    let key = AccessKeyRecord {
        key: AccessKey {
            id: AccessKeyId::generate(source),
            owner: id,
            name: format!("Key {tag}"),
            prefix: format!("{tag:08}"),
            secret_hash: Digest::new([tag; 32]),
            choice: KeyChoice::SeeOnly,
            created_at: at(1),
            expires_at: at(10_000),
            last_used_at: None,
            agent: None,
        },
        permissions: vec![Permission::SeeProjects, Permission::SeeIssues],
        projects: vec![project],
    };
    let grant = GrantRecord {
        grant: OAuthGrant {
            id: GrantId::generate(source),
            client: app,
            person: id,
            scope: KeyChoice::SeeOnly,
            allowed_at: at(1),
            last_used_at: None,
            ends_at: at(10_000),
            ended_at: None,
            ended: None,
        },
        projects: vec![project],
    };
    let (key_id, grant_id) = (key.key.id, grant.grant.id);
    let token = OAuthToken {
        secret_hash: Digest::new([tag.wrapping_add(1); 32]),
        grant: grant_id,
        kind: TokenKind::Access,
        created_at: at(1),
        expires_at: at(10_000),
        used_at: None,
        paused_at: None,
    };
    let code = OAuthCode {
        secret_hash: Digest::new([tag.wrapping_add(2); 32]),
        grant: grant_id,
        return_address: "http://127.0.0.1/callback".to_owned(),
        challenge: "challenge".to_owned(),
        expires_at: at(10_000),
        used_at: None,
    };
    change(storage, source, move |tx| {
        Box::pin(async move {
            AuthStorage::insert_person(tx, &owner, "hash", at(0)).await?;
            AuthStorage::insert_access_key(tx, &key).await?;
            AuthStorage::insert_grant(tx, &grant).await?;
            AuthStorage::insert_oauth_token(tx, &token).await?;
            AuthStorage::insert_oauth_code(tx, &code).await
        })
    })
    .await?;
    Ok((id, key_id, grant_id))
}

/// How many rows of `table` name `id` in `column`.
async fn naming(
    storage: &AuthStorage,
    table: impl IntoTableRef,
    column: impl IntoColumnRef,
    id: Vec<u8>,
) -> Result<i64, Failure> {
    let mut count = Query::select();
    count
        .expr_as(Expr::cust("COUNT(*)"), Computed::Total)
        .from(table)
        .and_where(Expr::col(column).eq(id));
    Ok(storage
        .database()
        .fetch_optional(&count)
        .await?
        .ok_or("no count")?
        .get(Computed::Total)?)
}

/// The rows of every kind of part of the key and of the grant, kind by kind.
async fn parts_of(
    storage: &AuthStorage,
    key: AccessKeyId,
    grant: GrantId,
) -> Result<[i64; 5], Failure> {
    Ok([
        naming(
            storage,
            AccessKeyPermissionRow::Table,
            AccessKeyPermissionRow::Key,
            key.stored(),
        )
        .await?,
        naming(
            storage,
            AccessKeyProjectRow::Table,
            AccessKeyProjectRow::Key,
            key.stored(),
        )
        .await?,
        naming(
            storage,
            OAuthGrantProjectRow::Table,
            OAuthGrantProjectRow::Grant,
            grant.stored(),
        )
        .await?,
        naming(
            storage,
            OAuthTokenRow::Table,
            OAuthTokenRow::Grant,
            grant.stored(),
        )
        .await?,
        naming(
            storage,
            OAuthCodeRow::Table,
            OAuthCodeRow::Grant,
            grant.stored(),
        )
        .await?,
    ])
}

#[tokio::test]
async fn priv_04_a_removal_deletes_the_parts_of_the_keys_and_connected_apps_of_the_person()
-> TestResult {
    each_database("priv_04_removal_parts", async |db| {
        let fixture = fixture(db).await?;
        let storage = &fixture.storage;
        let mut source = ids();
        let place = world(storage, &mut source, 1).await;
        let app = OAuthClient {
            id: OAuthClientId::generate(&mut source),
            name: "Claude Code".to_owned(),
            return_addresses: vec!["http://127.0.0.1/callback".to_owned()],
            registered_at: at(1),
        };
        let client = app.id;
        change(storage, &mut source, move |tx| {
            Box::pin(async move { AuthStorage::insert_oauth_client(tx, &app).await })
        })
        .await?;
        let (lea, lea_key, lea_grant) = with_key_and_app(
            storage,
            &mut source,
            ("lea@example.test", 3),
            (place.project, client),
        )
        .await?;
        let (_, max_key, max_grant) = with_key_and_app(
            storage,
            &mut source,
            ("max@example.test", 7),
            (place.project, client),
        )
        .await?;
        assert_eq!(
            parts_of(storage, lea_key, lea_grant).await?,
            [2, 1, 1, 1, 1]
        );
        // The steps of the change of a removal for these records: the modules delete the keys and
        // the grants with their parts, then every kind of the list goes by its links.
        change(storage, &mut source, move |tx| {
            Box::pin(async move {
                AuthStorage::delete_access_keys_of(tx, lea).await?;
                AuthStorage::delete_grants_of(tx, lea).await?;
                for (kind, links) in deleted_kinds() {
                    AuthStorage::delete_linked(tx, lea, &kind, links).await?;
                }
                Ok(())
            })
        })
        .await?;
        assert_eq!(parts_of(storage, lea_key, lea_grant).await?, [0; 5]);
        assert_eq!(
            parts_of(storage, max_key, max_grant).await?,
            [2, 1, 1, 1, 1]
        );
        Ok(())
    })
    .await
}
