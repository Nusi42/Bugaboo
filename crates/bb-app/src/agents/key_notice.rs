//! The notice before a key of an agent of the organization runs out (AUTH-08, ADR-0029): no person
//! answers for such an agent, so the administrators are told [`KEY_NOTICE_DAYS`] days before, while
//! there is time to make another key. The job is queued with the key, in the same change.

use bb_core::ErrorCode;
use bb_core::access_key::AccessKey;
use bb_core::agent::{AgentOwner, AgentState, KEY_NOTICE_DAYS};
use bb_core::event::{Actor as EventActor, RecordKind};
use bb_core::id::{AccessKeyId, AgentId};
use serde_json::{Value, json};

use crate::auth::{AppError, AuthStore, Ctx, entity, internal, set_to};
use crate::jobs::{JobKind, QueuedJob};
use crate::member::agent as member;

/// The members of the payload of the job.
mod payload {
    /// The agent.
    pub(super) const AGENT: &str = "agent";
    /// Its key.
    pub(super) const KEY: &str = "key";
}

/// An ID a payload holds.
fn id_in<T: std::str::FromStr>(job: &Value, name: &str) -> Result<T, AppError> {
    job.get(name)
        .and_then(Value::as_str)
        .and_then(|text| text.parse().ok())
        .ok_or(AppError::Refused(ErrorCode::InvalidRequest))
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The job that tells the administrators before `key` runs out, at once for a key that lasts
    /// no longer than the notice; none for a key of a person or of a person's agent.
    pub(crate) fn key_notice(&self, key: &AccessKey) -> Result<Option<QueuedJob>, AppError> {
        let (Some(agent), AgentOwner::Organization) =
            (key.agent, AgentOwner::of_account(key.owner))
        else {
            return Ok(None);
        };
        let at = key
            .expires_at
            .checked_sub(bb_core::time::days(KEY_NOTICE_DAYS))
            .unwrap_or(key.created_at)
            .max(key.created_at);
        self.queued(
            JobKind::AgentKeyRunsOutSoon,
            json!({ payload::AGENT: agent.to_string(), payload::KEY: key.id.to_string() }),
            at,
        )
        .map(Some)
    }

    /// The work of the job: writes the event that the notification is built from. A key that was
    /// deleted or ran out, or an agent that was stopped, leaves nothing to say.
    ///
    /// # Errors
    /// `request.invalid` for a payload that names no key, an internal error when the store fails.
    pub(crate) async fn run_agent_key_runs_out(&self, job: &Value) -> Result<(), AppError> {
        let agent: AgentId = id_in(job, payload::AGENT)?;
        let key: AccessKeyId = id_in(job, payload::KEY)?;
        let failed = |error| internal::<S>(&error);
        let store = self.store();
        let works = store
            .agent(agent)
            .await
            .map_err(failed)?
            .is_some_and(|found| found.state != AgentState::Stopped);
        let found = store
            .keys_of_agent(agent)
            .await
            .map_err(failed)?
            .into_iter()
            .map(|record| record.key)
            .find(|held| held.id == key && held.works_at(self.now()));
        let (true, Some(found)) = (works, found) else {
            return Ok(());
        };
        let event = self.event(
            EventActor::System,
            entity(RecordKind::Agent, agent),
            vec![
                set_to(member::KEY_RUNS_OUT, json!(found.name)),
                set_to(member::ENDS_AT, json!(found.expires_at.to_string())),
            ],
        )?;
        store
            .record_change(&event, |_| Box::pin(async { Ok(()) }))
            .await
            .map_err(failed)
    }
}
