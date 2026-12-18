//! The one plan of a new agent (AI-30, ADR-0029): the record and its event, the counting inside
//! the change, and who may create agents. Creating one agent and creating several run it.

use bb_core::ErrorCode;
use bb_core::agent::{
    Agent, AgentLimits, AgentOwner, AgentState, AgentSwitches, MOST_AGENTS,
    MOST_AGENTS_OF_THE_ORGANIZATION,
};
use bb_core::event::RecordKind;
use bb_core::id::{AgentId, UserId};
use bb_policy::Permission;
use serde_json::json;

use crate::auth::{AppError, AuthStore, Ctx, Stops, entity, set_to};

/// A new agent of `owner`, called `name` and made by `maker`: the one start of every agent. It is
/// *Active* with these limits, both switches off and nothing given to it.
pub(super) fn blank_agent<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    maker: UserId,
    owner: AgentOwner,
    name: String,
    limits: AgentLimits,
) -> Agent {
    Agent {
        id: AgentId::generate(&mut ctx.ids()),
        person: owner.person(),
        purpose: None,
        role: None,
        name,
        state: AgentState::Active,
        paused_for: None,
        changes_a_minute: limits.changes_a_minute,
        issues_at_once: limits.issues_at_once,
        attempts_on_one_issue: limits.attempts_on_one_issue,
        changes_of_an_import: None,
        // Off when it is made: only its person switches them on (ADR-0047, decision 6).
        may_hand_over: AgentSwitches::default().may_hand_over,
        may_undo: AgentSwitches::default().may_undo,
        offered_to: None,
        made_by: maker,
        made_at: ctx.now(),
        changed_by: None,
        version: 1,
    }
}

/// A new agent of `person`, called `name`, and the event that records it: the one plan of a new
/// agent of a person, for one agent and for several. It starts *Active* with the starting limits
/// and no work.
///
/// # Errors
/// An internal error when no ID or event can be made.
pub(super) fn new_agent<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    person: UserId,
    name: String,
    limits: AgentLimits,
) -> Result<(Agent, bb_core::event::DomainEvent), AppError> {
    let agent = blank_agent(ctx, person, AgentOwner::Person(person), name, limits);
    let event = ctx.event(
        crate::auth::by(person),
        entity(RecordKind::Agent, agent.id),
        vec![
            set_to("name", json!(agent.name)),
            set_to("state", json!(agent.state.code())),
            set_to(bb_core::version::FIELD, json!(agent.version)),
        ],
    )?;
    Ok((agent, event))
}

/// Inside the change that makes them: adds new agents of one person, or of the organization. The
/// agents of one owner are counted one change at a time, so two requests at the same moment cannot
/// both pass the most; past it the change stops (`S::aborted`).
pub(super) async fn insert_agents<S: AuthStore>(
    transaction: &mut S::Transaction,
    owner: AgentOwner,
    agents: &[Agent],
) -> Result<(), S::Error> {
    let most = match owner {
        AgentOwner::Person(_) => MOST_AGENTS,
        AgentOwner::Organization => MOST_AGENTS_OF_THE_ORGANIZATION,
    };
    S::lock_agents_of(transaction, owner).await?;
    let held = S::agent_count_of_in(transaction, owner).await?;
    let after = usize::try_from(held).map(|held| held.saturating_add(agents.len()));
    if after.map_or(true, |after| after > most) {
        return Err(S::aborted());
    }
    for agent in agents {
        S::insert_agent(transaction, agent).await?;
    }
    Ok(())
}

/// How a change that creates agents is answered when it stops: past the most agents
/// (`request.invalid`), or a name the person has used already (`name.taken`).
pub(super) const CREATING_STOPS: Stops =
    Stops::new(ErrorCode::InvalidRequest, ErrorCode::NameTaken);

impl<S: AuthStore> Ctx<'_, S> {
    /// Refuses a person who holds *Create agents that work for you* in no project.
    ///
    /// # Errors
    /// `access.forbidden` for such a person.
    pub(super) async fn ensure_may_create_agents(&self, person: UserId) -> Result<(), AppError> {
        if self
            .projects_where(person, Permission::CreateAgents)
            .await?
            .is_empty()
        {
            return Err(AppError::Refused(ErrorCode::Forbidden));
        }
        Ok(())
    }
}
