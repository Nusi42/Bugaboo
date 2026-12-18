//! Access keys (AUTH-07, SEC-14, SEC-15, ADR-0025 decision 8): keys for scripts and apps that can
//! only do less than their owner, and the use cases that make, list and delete them.
//!
//! The rules that hold in every use case here:
//! - a key is `bb_` + a public prefix + a 256-bit secret; only a hash of the secret is stored, and
//!   the secret is returned once, with the answer that makes the key;
//! - every key runs out, after the organization's default number of days unless the person picks
//!   another date, never later than the organization's longest time (a moment a few minutes
//!   past it, from a device clock that is a little fast, is cut to it);
//! - a key has no permissions of its own: at every request it is its owner's evaluation narrowed
//!   by its choice and its projects (`Ctx::evaluation_of`), so it follows its owner losing a role
//!   at once and never holds more than the owner;
//! - an expired, a deleted, an unknown and a malformed key get the same answer, and nothing says
//!   which; guessing is limited per network by the failures of the network;
//! - no key reaches the owner's own sign-in data (password, passkeys, second step, sessions, access
//!   keys): those use cases start at a session, which a key is not;
//! - making and deleting a key, and a key turned away, go into the security log (the network
//!   shortened, never the secret and never the prefix of a key that is not known).

use std::collections::BTreeSet;

use bb_auth::{AccessKeySecret, same_digest};
use bb_core::ErrorCode;
use bb_core::access_key::{KeyChoice, MOST_KEYS, MOST_PROJECTS};
use bb_core::agent::{AgentOwner, MOST_AGENT_KEYS};
use bb_core::backup::replay::ReplayKind;
use bb_core::event::{DomainEvent, EntityRef, RecordKind};
use bb_core::id::{AccessKeyId, AgentId, ProjectId, UserId};
use bb_core::paging::{Cut, SkipCursor, page_len, read_len, read_time_cursor, write_time_cursor};
use bb_core::sign_in::{SecurityAction, SessionStage};
use bb_core::time::days;
use bb_policy::guards::Refusal;
use bb_policy::{Authorized, Choice, Narrowing, Permission, Place};
use jiff::Timestamp;
use serde_json::json;

use super::ctx::Ctx;
use super::error::{AppError, Stops, change_failed, internal};
use super::events::{by, entity, set_to};
use super::key_plan::{KeyWanted, key_end};
use super::store::{AccessKeyRecord, AuthStore};
use super::types::{
    AccessKeyPage, AccessKeyRules, AccessKeyRulesQuery, AccessKeyView, AccessKeysQuery,
    CreateAccessKey, CreatedAccessKey, DeleteAccessKey, Done, ProjectChoicePage,
    ProjectChoicesQuery, RequireSessionQuery, SeeOwnCertificateQuery, SeeServerStatusQuery,
};
use crate::access::{Actor, CredentialSource, KeyInUse};
use crate::agent_work::queue;
use crate::agents::{ensure_may_give_agent_in, organization_agent_in};
use crate::input::{clean_name, cursor_or_invalid};
use crate::privacy::replay::taken_back_in;
use crate::walk::{Walk, fill_past_hidden};

/// The purpose under which guessing keys is counted per network (`Ctx::reserve_network`).
const GUESSING: &str = "access-key";

/// What a choice with its single permissions and its projects narrows a person to: the one place
/// that turns *What it may do* into a [`Narrowing`], for access keys and for the grants of AI apps
/// alike (ADR-0042: what no key holds, no grant holds).
pub(crate) fn narrowing_for(
    choice: KeyChoice,
    permissions: &[Permission],
    projects: &[ProjectId],
) -> Narrowing {
    let narrowing = match choice {
        KeyChoice::SeeOnly => Narrowing::see_only(),
        KeyChoice::SeeAndChange => Narrowing::see_and_change(),
        KeyChoice::Everything => Narrowing::everything(),
        KeyChoice::Permissions => Narrowing::new(Choice::Permissions(
            permissions.iter().copied().collect::<BTreeSet<_>>(),
        )),
    };
    if projects.is_empty() {
        narrowing
    } else {
        narrowing.in_projects(projects.iter().copied().collect())
    }
}

/// What a key narrows its owner to: its choice and its projects.
pub(crate) fn narrowing_of(record: &AccessKeyRecord) -> Narrowing {
    narrowing_for(record.key.choice, &record.permissions, &record.projects)
}

/// The moment cut to the minute: the last use of a key is kept to the minute (PRIV-02: no more
/// exact than a purpose needs), and a busy key writes at most once a minute.
pub(crate) fn to_the_minute(moment: Timestamp) -> Timestamp {
    let seconds = moment.as_second();
    Timestamp::from_second(seconds - seconds.rem_euclid(60)).unwrap_or(moment)
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The answer for a secret that no credential of its kind has (a guess, or one that ran out):
    /// the answer of any credential that does not work, counted as a try of the network and
    /// written down without a person, because who sent it is not known (SEC-14). The one way an
    /// access key and the access token of an app are turned away.
    pub(crate) async fn credential_guessed(
        &self,
        purpose: &'static str,
        action: SecurityAction,
    ) -> AppError {
        let slot = match self.reserve_network(purpose) {
            Ok(slot) => slot,
            Err(error) => return error,
        };
        self.slot_failed(slot, None).await;
        self.note(action, None, None).await;
        AppError::Refused(ErrorCode::NotSignedIn)
    }

    /// A credential follows its owner's two-step requirement: a person who has to set up a second
    /// step cannot get around it with a key or an app (ADR-0025, decision 8; M2-F46).
    ///
    /// # Errors
    /// `auth.second-step-required` while the owner has to set up a second step.
    pub(crate) async fn owner_may_use_credential(
        &self,
        owner: UserId,
        action: SecurityAction,
        subject: EntityRef,
    ) -> Result<(), AppError> {
        if self.must_set_up_second_step(owner).await? {
            self.note(action, Some(owner), Some(subject)).await;
            return Err(AppError::Refused(ErrorCode::SecondStepRequired));
        }
        Ok(())
    }

    /// A project the person may not know about is not one they can name, whether it exists or not.
    pub(crate) async fn ensure_projects_known(
        &self,
        actor: &Actor,
        projects: &[ProjectId],
    ) -> Result<(), AppError> {
        for project in projects {
            let access = self.evaluation_of(actor, Place::Project(*project)).await?;
            if !access.knows_project() {
                return Err(AppError::Refused(ErrorCode::NotFound));
            }
        }
        Ok(())
    }

    /// Who is responsible for a key that `person` makes or deletes, and the account it belongs to:
    /// the person, also for the key of an agent of theirs, or an agent of the organization.
    async fn key_holder(
        &self,
        person: UserId,
        agent: Option<AgentId>,
    ) -> Result<(AgentOwner, UserId), AppError> {
        let Some(agent) = agent else {
            return Ok((AgentOwner::Person(person), person));
        };
        let found = self.agent_whose_keys(person, agent).await?;
        Ok((found.owner(), found.account()))
    }

    /// A person has at most `MOST_KEYS` keys.
    async fn ensure_room_for_a_key(&self, owner: UserId) -> Result<(), AppError> {
        let held = self
            .store()
            .access_key_count(owner)
            .await
            .map_err(|error| internal::<S>(&error))?;
        if usize::try_from(held).map_or(true, |held| held >= MOST_KEYS) {
            return Err(ErrorCode::InvalidRequest.into());
        }
        Ok(())
    }

    /// The key and its owner behind this text, if it is a key that works now.
    async fn working_key(
        &self,
        key_text: &str,
    ) -> Result<Option<(AccessKeyRecord, bb_core::person::Person)>, AppError> {
        let Some(secret) = AccessKeySecret::parse(key_text) else {
            return Ok(None);
        };
        let hash = secret.hash();
        let Some(record) = self
            .store()
            .access_key_by_hash(&hash)
            .await
            .map_err(|error| internal::<S>(&error))?
        else {
            return Ok(None);
        };
        // The lookup is by hash; this comparison is for the record that came back. The prefix of
        // the key as it was presented has to be the one that is stored, so the text of a key is
        // only ever one text.
        if !same_digest(&record.key.secret_hash, &hash)
            || record.key.prefix != secret.prefix()
            || !record.key.works_at(self.now())
        {
            return Ok(None);
        }
        // The key of an agent of the organization belongs to no person: it works with the account
        // of the agent, whose state `agent_narrowing` asks.
        let owner = match AgentOwner::of_account(record.key.owner) {
            AgentOwner::Person(person) => self.active_person(person).await?,
            AgentOwner::Organization => Box::pin(self.account_known(record.key.owner)).await?,
        };
        let Some(owner) = owner else {
            return Ok(None);
        };
        Ok(Some((record, owner)))
    }

    /// The owner of the access key a script came with, narrowed by the key at every use.
    ///
    /// The key is looked at first, and a key that works never touches the limit on guessing: only
    /// a lookup that fails is a try of the network (SEC-14). So keys used at the same time, or by
    /// somebody on a network where others have been guessing, are never made to wait; a guess is
    /// the only thing a network over its limit is answered with a wait.
    ///
    /// # Errors
    /// `auth.not-signed-in` for a key that does not work, whatever the reason (expired,
    /// deleted, unknown, malformed); 429 when that is a guess of a network over its limit;
    /// `auth.second-step-required` while the owner has to set up a second step.
    pub(crate) async fn key_actor(&self, key_text: &str) -> Result<Actor, AppError> {
        let Some((record, owner)) = self.working_key(key_text).await? else {
            return Err(self
                .credential_guessed(GUESSING, SecurityAction::AccessKeyRefused)
                .await);
        };
        // A key follows its owner's two-step requirement: a person who has to set up a second
        // step cannot get around it with a key (ADR-0025, decision 8; M2-F46).
        // Nobody signs in as an agent of the organization, so it has no second step.
        if let Some(person) = owner.id.person() {
            let subject = entity(RecordKind::AccessKey, record.key.id);
            self.owner_may_use_credential(person, SecurityAction::AccessKeyRefused, subject)
                .await?;
        }
        self.via_key
            .store(true, std::sync::atomic::Ordering::Relaxed);
        // A busy key does not write at all within the minute it was last used in.
        let minute = to_the_minute(self.now());
        if record.key.last_used_at != Some(minute) {
            self.store()
                .touch_access_key(record.key.id, minute)
                .await
                .map_err(|error| internal::<S>(&error))?;
        }
        let (narrowing, agent) = match record.key.agent {
            Some(agent) => (self.agent_narrowing(&agent, &owner).await?, Some(agent)),
            None => (narrowing_of(&record), None),
        };
        Ok(Actor {
            person: owner,
            key: Some(KeyInUse {
                source: CredentialSource::Key(record.key.id),
                narrowing,
                agent,
            }),
        })
    }

    /// The answer for an access key that was used where only a session goes: the owner's own
    /// sign-in data. A key that works is written down with its owner; one that does not gets the
    /// answer of any key that does not work.
    pub(crate) async fn key_on_sign_in_data(&self, key_text: &str) -> AppError {
        match self.key_actor(key_text).await {
            Ok(actor) => {
                let subject = match actor.key.as_ref().map(|key| &key.source) {
                    Some(CredentialSource::Key(id)) => Some(entity(RecordKind::AccessKey, *id)),
                    _ => None,
                };
                self.note(
                    SecurityAction::AccessKeyRefused,
                    Some(actor.person.id),
                    subject,
                )
                .await;
                AppError::Refused(ErrorCode::AccessKeyNotAllowed)
            }
            Err(error) => error,
        }
    }

    /// The key as its owner sees it in the list.
    pub(crate) async fn key_view(
        &self,
        actor: &Actor,
        record: &AccessKeyRecord,
    ) -> Result<AccessKeyView, AppError> {
        let mut projects = Vec::new();
        for project in &record.projects {
            projects.push(self.project_label(actor, *project).await?);
        }
        Ok(AccessKeyView {
            id: record.key.id,
            name: record.key.name.clone(),
            prefix: record.key.prefix.clone(),
            choice: record.key.choice,
            permissions: record.permissions.clone(),
            projects,
            created_at: record.key.created_at,
            expires_at: record.key.expires_at,
            last_used_at: record.key.last_used_at,
            expired: record.key.expires_at <= self.now(),
        })
    }
}

/// Five minutes: how far past the longest time a picked moment may be and still be cut to it instead of refused:
/// a device whose clock is a little fast works out the end of the latest day a few minutes late.
const CLOCK_SLACK_SECONDS: i64 = 300;

/// When a key made now stops working: the moment the person picked, or the default number of days;
/// in the future and at most the organization's longest time. A moment at most
/// [`CLOCK_SLACK_SECONDS`] after the longest time is cut to it; a later one is `request.invalid`.
pub(super) fn expiry(
    now: Timestamp,
    picked: Option<Timestamp>,
    default_days: i64,
    longest_days: i64,
) -> Result<Timestamp, AppError> {
    // A default longer than the longest time is cut to it: the longest time is the rule.
    let default_days = default_days.min(longest_days);
    let after = |count| now.as_second().saturating_add(days(count).as_secs());
    let latest = after(longest_days);
    let wanted = picked.map_or_else(|| after(default_days), Timestamp::as_second);
    if wanted <= now.as_second() || wanted > latest.saturating_add(CLOCK_SLACK_SECONDS) {
        return Err(ErrorCode::InvalidRequest.into());
    }
    Timestamp::from_second(wanted.min(latest)).map_err(|_| ErrorCode::InvalidRequest.into())
}

/// Checks *What it may do* and its permissions: single permissions only with the choice *More
/// options*, and at least one then.
fn clean_choice(
    choice: KeyChoice,
    permissions: &[Permission],
) -> Result<Vec<Permission>, AppError> {
    let wanted: BTreeSet<Permission> = permissions.iter().copied().collect();
    // Single permissions come with the choice *More options* and only with it, and never one a
    // key does not hold (inviting people, changing roles: `NOT_FOR_KEYS`).
    if (choice == KeyChoice::Permissions) == wanted.is_empty()
        || !wanted.iter().all(|permission| permission.keys_may_hold())
    {
        return Err(ErrorCode::InvalidRequest.into());
    }
    Ok(wanted.into_iter().collect())
}

/// A try at making the key: a new secret, the key made from `draft` with it, and the event that
/// names what the key may do and when it runs out; never the secret or its hash. The public
/// prefix is 8 symbols and unique, so two keys can (very rarely) draw the same one: the store
/// refuses the second, and the key is made once more with a new secret. `maker` is who makes it:
/// the owner of the key, or an administrator for an agent of the organization.
pub(crate) fn a_try_at_the_key<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    draft: &AccessKeyRecord,
    maker: UserId,
) -> Result<(AccessKeySecret, AccessKeyRecord, DomainEvent), AppError> {
    let secret = AccessKeySecret::generate()?;
    let mut stored = draft.clone();
    secret.prefix().clone_into(&mut stored.key.prefix);
    stored.key.secret_hash = secret.hash();
    let event = ctx.event(
        by(maker),
        entity(RecordKind::AccessKey, stored.key.id),
        vec![
            set_to("name", json!(stored.key.name)),
            set_to("choice", json!(stored.key.choice.code())),
            set_to("expires_at", json!(stored.key.expires_at.to_string())),
            set_to(
                "agent",
                json!(stored.key.agent.map(|agent| agent.to_string())),
            ),
        ],
    )?;
    Ok((secret, stored, event))
}

/// Stores a new key in the change that makes it. The keys of one agent are counted one change at a
/// time. A renewed key is taken back in the same change, and the change stops unless exactly that
/// key went.
pub(crate) async fn insert_key<S: AuthStore>(
    transaction: &mut S::Transaction,
    stored: &AccessKeyRecord,
    agent: Option<AgentId>,
    renews: Option<AccessKeyId>,
) -> Result<(), S::Error> {
    if let (Some(agent), None) = (agent, renews) {
        S::lock_agents_of(transaction, AgentOwner::of_account(stored.key.owner)).await?;
        let held = S::agent_key_count_in(transaction, agent).await?;
        if usize::try_from(held).map_or(true, |held| held >= MOST_AGENT_KEYS) {
            return Err(S::refused(Refusal::TooMuch));
        }
    }
    S::insert_access_key(transaction, stored).await?;
    if let Some(old) = renews {
        if !S::delete_access_key(transaction, stored.key.owner, old).await? {
            return Err(S::aborted());
        }
        // The old key is taken back: a restore must not bring it back (ADR-0044, decision 8).
        taken_back_in::<S, _>(
            transaction,
            stored.key.created_at,
            ReplayKind::AccessKey,
            [old],
        )
        .await?;
    }
    Ok(())
}

/// Creates an access key for the person. The key is returned once; only a hash of its secret is
/// kept. The password is asked again, so a stolen session cannot make a key that outlives it.
///
/// # Errors
/// `auth.wrong-credentials` for a wrong password, `request.invalid` for a name, a date, a choice
/// or a project that cannot be used (or too many keys), `resource.not-found` for a project the
/// person may not know about, `access.too-much` for an agent of the organization whose role the
/// person could not give, `auth.access-key-not-allowed` for a key.
pub async fn create_access_key<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: CreateAccessKey,
) -> Result<Authorized<CreatedAccessKey>, AppError> {
    let record = ctx.active(&input.session_token).await?;
    ctx.confirm_password(&record.person, input.password).await?;
    let person = record.person.id;
    // Whose key it is: the person's, or the account of an agent of the organization.
    let (responsible, owner) = ctx.key_holder(person, input.agent).await?;
    let name = match (input.agent, input.renews) {
        (Some(agent), Some(old)) => ctx.renewed_key_name(responsible, agent, old).await?,
        (None, Some(_)) => return Err(ErrorCode::InvalidRequest.into()),
        _ => clean_name(&input.name)?,
    };
    if let (Some(agent), None) = (input.agent, input.renews) {
        ctx.agent_for_a_key(responsible, agent).await?;
    }
    let permissions = clean_choice(input.choice, &input.permissions)?;
    let projects: Vec<ProjectId> = input
        .projects
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if projects.len() > MOST_PROJECTS {
        return Err(ErrorCode::InvalidRequest.into());
    }
    // A project the person may not know about is not one they can name, whether it exists or not.
    let actor = Actor {
        person: record.person.clone(),
        key: None,
    };
    ctx.ensure_projects_known(&actor, &projects).await?;
    let settings = ctx.settings().await?;
    let expires_at = key_end(ctx.now(), input.expires_at.as_deref(), &settings)?;
    // The keys of agents are not counted among the person's own keys.
    if input.agent.is_none() {
        ctx.ensure_room_for_a_key(person).await?;
    }
    let draft = KeyWanted {
        name,
        choice: input.choice,
        permissions,
        projects,
        expires_at,
        agent: input.agent,
    }
    .draft(ctx, owner);
    let mut clashed = false;
    let (secret, stored) = loop {
        let (secret, stored, event) = a_try_at_the_key(ctx, &draft, person)?;
        let to_store = stored.clone();
        let (renews, agent) = (input.renews, input.agent);
        let notice = ctx.key_notice(&stored.key)?;
        let now = ctx.now();
        let result = ctx
            .store()
            .record_change(&event, move |transaction| {
                Box::pin(async move {
                    // Its holder has the role and groups of an agent of the organization.
                    if let Some(agent) = agent
                        && let Some((found, places)) =
                            organization_agent_in::<S>(transaction, agent).await?
                    {
                        let all = (&found, &places);
                        ensure_may_give_agent_in::<S>(transaction, person, all, None).await?;
                    }
                    insert_key::<S>(transaction, &to_store, agent, renews).await?;
                    match notice {
                        Some(job) => queue::<S>(transaction, &job, now).await,
                        None => Ok(()),
                    }
                })
            })
            .await;
        match result {
            Ok(()) => break (secret, stored),
            Err(error) if S::is_duplicate(&error) && !clashed => clashed = true,
            Err(error) => {
                return Err(change_failed::<S>(
                    &error,
                    Stops::new(ErrorCode::NotFound, ErrorCode::InvalidRequest),
                ));
            }
        }
    };
    ctx.write_replay_list().await;
    ctx.note(
        SecurityAction::AccessKeyCreated,
        Some(person),
        Some(entity(RecordKind::AccessKey, stored.key.id)),
    )
    .await;
    let access = ctx.evaluate(person, Place::Organization).await?;
    let key = ctx.key_view(&actor, &stored).await?;
    Ok(access.authorize(CreatedAccessKey {
        key,
        secret: secret.encode().as_str().to_owned(),
    }))
}

/// Deletes an access key of the person at once. A deleted key cannot come back.
///
/// # Errors
/// `resource.not-found` for a key that is not the person's (it does not say whether it exists).
pub async fn delete_access_key<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DeleteAccessKey,
) -> Result<Done, AppError> {
    let record = ctx.active(&input.session_token).await?;
    let (person, id) = (record.person.id, input.id);
    let (_, owner) = ctx.key_holder(person, input.agent).await?;
    if let Some(agent) = input.agent {
        let keys = ctx
            .store()
            .keys_of_agent(agent)
            .await
            .map_err(|error| internal::<S>(&error))?;
        if !keys
            .iter()
            .any(|key| key.key.id == id && key.key.owner == owner)
        {
            return Err(AppError::Refused(ErrorCode::NotFound));
        }
    }
    let event = ctx.event(
        by(person),
        entity(RecordKind::AccessKey, id),
        vec![super::events::changed("access_key")],
    )?;
    let now = ctx.now();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                if S::delete_access_key(transaction, owner, id).await? {
                    taken_back_in::<S, _>(transaction, now, ReplayKind::AccessKey, [id]).await
                } else {
                    Err(S::aborted())
                }
            })
        })
        .await
        .map_err(|error| change_failed::<S>(&error, Stops::both(ErrorCode::NotFound)))?;
    ctx.note(
        SecurityAction::AccessKeyDeleted,
        Some(person),
        Some(entity(RecordKind::AccessKey, id)),
    )
    .await;
    ctx.write_replay_list().await;
    Ok(Done)
}

/// The access keys of the person, one page at a time (newest first).
///
/// # Errors
/// `request.invalid` for a cursor that is not one.
pub async fn access_keys<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: AccessKeysQuery,
) -> Result<Authorized<AccessKeyPage>, AppError> {
    let record = ctx.active(&input.session_token).await?;
    let owner: UserId = record.person.id;
    let len = page_len(Some(input.limit));
    let after = cursor_or_invalid(input.cursor.as_deref(), read_time_cursor)?;
    let page = Cut::of(
        ctx.store()
            .access_keys_of(owner, after, read_len(len))
            .await
            .map_err(|error| internal::<S>(&error))?,
        len,
    );
    let next_cursor = page.next_cursor(|last| write_time_cursor(last.key.created_at, last.key.id));
    let found = page.items;
    let actor = Actor {
        person: record.person,
        key: None,
    };
    let mut items = Vec::new();
    for key in &found {
        items.push(ctx.key_view(&actor, key).await?);
    }
    let access = ctx.evaluate(owner, Place::Organization).await?;
    Ok(access.authorize(AccessKeyPage { items, next_cursor }))
}

/// How long a new access key lives in this organization: the default number of days (never more
/// than the longest time) and the longest time.
///
/// # Errors
/// `auth.not-signed-in` without a session.
pub async fn access_key_rules<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: AccessKeyRulesQuery,
) -> Result<Authorized<AccessKeyRules>, AppError> {
    let record = ctx.active(&input.session_token).await?;
    let settings = ctx.settings().await?;
    let access = ctx.evaluate(record.person.id, Place::Organization).await?;
    Ok(access.authorize(AccessKeyRules {
        default_days: settings
            .access_key_default_days
            .min(settings.access_key_longest_days),
        longest_days: settings.access_key_longest_days,
        // What a key never holds is not offered.
        permissions: Permission::ALL
            .iter()
            .filter(|permission| permission.keys_may_hold())
            .map(|permission| (*permission, permission.topic()))
            .collect(),
    }))
}

/// The projects to choose from for an access key, walked by [`fill_past_hidden`]: a person who sees
/// few of many projects gets a short page and a cursor, not a slow answer.
struct ProjectChoices<'a, 'c, S: AuthStore> {
    ctx: &'a Ctx<'c, S>,
    actor: &'a Actor,
}

impl<S: AuthStore> Walk for ProjectChoices<'_, '_, S> {
    type Row = super::types::ProjectChoice;
    type Key = bb_core::project::ShortName;

    async fn fetch(
        &mut self,
        after: Option<&Self::Key>,
        skip: u64,
        limit: u64,
    ) -> Result<Vec<super::types::ProjectChoice>, AppError> {
        self.ctx
            .store()
            .projects_after(after.map(bb_core::project::ShortName::as_str), skip, limit)
            .await
            .map_err(|error| internal::<S>(&error))
    }

    async fn keeps(&mut self, project: &super::types::ProjectChoice) -> Result<bool, AppError> {
        let access = self
            .ctx
            .evaluation_of(self.actor, Place::Project(project.id))
            .await?;
        Ok(access.knows_project())
    }

    fn key_of(project: &super::types::ProjectChoice) -> Result<Self::Key, AppError> {
        bb_core::project::ShortName::new(&project.short_name)
            .map_err(|_| AppError::Internal("a stored short name does not read".to_owned()))
    }
}

/// The projects the person may choose for an access key: those they know about, by short name, a
/// page at a time (see [`SkipCursor`] for what the cursor holds).
///
/// # Errors
/// `request.invalid` for a cursor that is not one of these.
pub async fn project_choices<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ProjectChoicesQuery,
) -> Result<Authorized<ProjectChoicePage>, AppError> {
    let record = ctx.active(&input.session_token).await?;
    let owner = record.person.id;
    let limit = usize::try_from(bb_core::paging::page_size(Some(input.limit))).unwrap_or(1);
    let start = SkipCursor::read(input.cursor.as_deref())
        .ok_or(AppError::Refused(ErrorCode::InvalidRequest))?;
    let actor = Actor {
        person: record.person,
        key: None,
    };
    let filled =
        fill_past_hidden(&mut ProjectChoices { ctx, actor: &actor }, &start, limit).await?;
    let access = ctx.evaluate(owner, Place::Organization).await?;
    Ok(access.authorize(ProjectChoicePage {
        items: filled.rows,
        next_cursor: filled.next.as_ref().map(SkipCursor::write),
    }))
}

/// Whether the person behind a session, or behind an access key, may see how the server is doing:
/// a key counts with the narrowing it has, so a key that may see the status is let in.
///
/// # Errors
/// `auth.not-signed-in`, `auth.access-key-not-allowed` never (a key is the actor here),
/// `access.forbidden` without the permission.
pub async fn see_server_status<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: SeeServerStatusQuery,
) -> Result<Authorized<Done>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = ctx
        .require(&actor, Permission::SeeStatus, Place::Organization)
        .await?;
    Ok(access.authorize(Done))
}

/// Whether the person may see where the certificate the server created itself is, and download it
/// for the AI apps of the organization: only with *Change organization settings*.
///
/// # Errors
/// `auth.not-signed-in` without a session, `auth.forbidden` without the permission.
pub async fn see_own_certificate<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: SeeOwnCertificateQuery,
) -> Result<Authorized<Done>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = ctx
        .require(
            &actor,
            Permission::ChangeOrganizationSettings,
            Place::Organization,
        )
        .await?;
    Ok(access.authorize(Done))
}

/// Who asks, judged before anything else is read: an access key is turned away (and written into
/// the security log) from the routes of the person's own sign-in data before a malformed body or
/// an address that does not exist gets an answer of its own. A session passes.
///
/// # Errors
/// `auth.access-key-not-allowed` for a key, `auth.not-signed-in` for no session.
pub async fn require_session<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: RequireSessionQuery,
) -> Result<Done, AppError> {
    ctx.session(&input.session_token, SessionStage::Active)
        .await
        .map(|_| Done)
}

#[cfg(test)]
mod tests {
    use super::{CLOCK_SLACK_SECONDS, expiry};
    use bb_core::ErrorCode;
    use bb_core::time::SECONDS_PER_DAY;
    use jiff::Timestamp;

    const NOW: i64 = 1_800_000_000;
    const LONGEST: i64 = 30;

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(second).expect("a moment")
    }

    fn latest() -> i64 {
        NOW + LONGEST * SECONDS_PER_DAY
    }

    fn picked(second: i64) -> Result<i64, Option<ErrorCode>> {
        expiry(at(NOW), Some(at(second)), 90, LONGEST)
            .map(Timestamp::as_second)
            .map_err(|error| error.code())
    }

    #[test]
    fn auth_07_a_key_without_a_picked_day_runs_the_default_cut_to_the_longest_time() {
        let made = expiry(at(NOW), None, 90, LONGEST).expect("a key");
        assert_eq!(made.as_second(), latest());
        let made = expiry(at(NOW), None, 7, LONGEST).expect("a key");
        assert_eq!(made.as_second(), NOW + 7 * SECONDS_PER_DAY);
    }

    #[test]
    fn auth_07_a_picked_moment_up_to_the_longest_time_stands() {
        assert_eq!(picked(latest()), Ok(latest()));
        assert_eq!(picked(NOW + 1), Ok(NOW + 1));
    }

    #[test]
    fn auth_07_a_moment_a_little_after_the_longest_time_is_cut_to_it_for_a_clock_that_is_fast() {
        assert_eq!(picked(latest() + 1), Ok(latest()));
        assert_eq!(picked(latest() + CLOCK_SLACK_SECONDS), Ok(latest()));
    }

    #[test]
    fn auth_07_a_moment_later_than_the_slack_or_not_in_the_future_is_refused() {
        assert_eq!(
            picked(latest() + CLOCK_SLACK_SECONDS + 1),
            Err(Some(ErrorCode::InvalidRequest))
        );
        assert_eq!(picked(NOW), Err(Some(ErrorCode::InvalidRequest)));
        assert_eq!(picked(NOW - 1), Err(Some(ErrorCode::InvalidRequest)));
    }
}
