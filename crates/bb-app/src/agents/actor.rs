//! The agent as the actor of a request (AI-30, ADR-0029): who the request is from when it comes with
//! the key of an agent.

use std::collections::BTreeSet;

use bb_core::ErrorCode;
use bb_core::agent::{Agent, AgentLimits, AgentOwner, AgentState, MOST_AGENT_KEYS};
use bb_core::agent_work::StopCause;
use bb_core::ai::ToolCaller;
use bb_core::id::{AccessKeyId, AgentId, ProjectId, UserId};
use bb_core::person::Person;
use bb_core::settings::{
    AGENTS_MAXIMUM_ATTEMPTS_ON_ONE_ISSUE, AGENTS_MAXIMUM_CHANGES_A_MINUTE,
    AGENTS_MAXIMUM_ISSUES_AT_ONCE, AGENTS_OF_THE_ORGANIZATION_ENABLED,
};
use bb_policy::{Narrowing, Permission};

use crate::auth::{AppError, AuthStore, Ctx, internal};

impl<S: AuthStore> Ctx<'_, S> {
    /// What the agent behind an agent key narrows its person to, and the request counts as the
    /// agent's from here on (what it changes is recorded as made by the agent).
    ///
    /// The agent is looked at at every request, so a person who stops it, pauses it or hands it
    /// to somebody else stops it at once. Its work is read through the port; until hand-overs and
    /// standing rules exist it has none and counts nowhere. Where its person loses *Create agents
    /// that work for you* the agent counts nowhere, because the policy cuts it there
    /// (`Narrowing::agent`).
    ///
    /// # Errors
    /// `auth.not-signed-in`, like any key that does not work, for an agent that is not there, is
    /// not active, or does not belong to the owner of the key (an agent of the organization belongs
    /// to its own account).
    pub(crate) async fn agent_narrowing(
        &self,
        agent: &AgentId,
        owner: &Person,
    ) -> Result<Narrowing, AppError> {
        let found = self
            .store()
            .agent(*agent)
            .await
            .map_err(|error| internal::<S>(&error))?;
        let Some(found) = found.filter(|found| found.may_act() && found.account() == owner.id)
        else {
            return Err(AppError::Refused(ErrorCode::NotSignedIn));
        };
        let Some(person) = found.person else {
            return Box::pin(self.organization_narrowing(&found)).await;
        };
        // A person who holds the permission to create agents in no project any more has lost the
        // right to agents: the agent's next request is refused (AI-30).
        let shown = self.shown_with_levels(person, None).await?;
        // The rights read for the view are the rights of the person at every place: the request
        // decides from them and does not read them again.
        self.remember_policy(person, shown.policy());
        if !shown.holds_anywhere(Permission::CreateAgents) {
            // The person has lost the right to agents: the work they gave stops (AI-33).
            self.stop_work_of_agent(found.id, StopCause::AccessLost)
                .await?;
            return Err(AppError::Refused(ErrorCode::NotSignedIn));
        }
        // Agents off for the organization refuse every agent; off for a project, they work nowhere
        // in it or below it.
        if !self.agents_on_in_the_organization().await? {
            return Err(AppError::Refused(ErrorCode::NotSignedIn));
        }
        // The change this request makes is counted against the limits of the agent before anything
        // is written; over the limit the agent is paused and the request is refused.
        self.count_agent_change(&found).await?;
        let reach = self.reach_of_agent_now(found.id).await?;
        let off = self.agents_off_in(&shown).await?;
        *crate::auth::locked(&self.acting_agent) = Some((found.id, person));
        Ok(Narrowing::agent(person, reach.projects.clone(), off))
    }

    /// What an agent of the organization is narrowed to: its projects, and what no agent holds
    /// (ADR-0029). It is bound to no hand-over, the switch *Agents* does not count for it and no
    /// person's rights do; its own switch does, and its limit of changes a minute.
    ///
    /// # Errors
    /// `auth.not-signed-in` while *Agents of the organization may work* is off,
    /// `agent.limit-reached` for a change past its limit.
    async fn organization_narrowing(&self, found: &Agent) -> Result<Narrowing, AppError> {
        if !self.agents_of_the_organization_on().await? {
            return Err(AppError::Refused(ErrorCode::NotSignedIn));
        }
        self.count_agent_change(found).await?;
        let places = self
            .store()
            .agent_places(vec![found.id])
            .await
            .map_err(|error| internal::<S>(&error))?
            .remove(&found.id)
            .unwrap_or_default();
        *crate::auth::locked(&self.acting_agent) = Some((found.id, found.account()));
        Ok(Narrowing::agent_of_the_organization(places.projects))
    }

    /// Whether the request comes from an agent of the organization, once its key was read.
    pub(crate) fn acts_for_the_organization(&self) -> bool {
        crate::auth::locked(&self.acting_agent)
            .is_some_and(|(_, account)| account.agent().is_some())
    }

    /// Whether agents of the organization may work at all: a switch of its own.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn agents_of_the_organization_on(&self) -> Result<bool, AppError> {
        Ok(self
            .setting_layers_of(None)
            .await?
            .yes(&AGENTS_OF_THE_ORGANIZATION_ENABLED))
    }

    /// Who is responsible for an agent whose keys `person` may make and delete: the person, for
    /// their own agent, and the organization, for an administrator.
    ///
    /// # Errors
    /// `resource.not-found` for anybody else's agent.
    pub(crate) async fn owner_of_keys(
        &self,
        person: UserId,
        agent: AgentId,
    ) -> Result<AgentOwner, AppError> {
        let found = self
            .store()
            .agent(agent)
            .await
            .map_err(|error| internal::<S>(&error))?
            .ok_or(AppError::Refused(ErrorCode::NotFound))?;
        let may = match found.owner() {
            AgentOwner::Person(owner) => owner == person,
            AgentOwner::Organization => self.administers_agents(person).await?,
        };
        if may {
            Ok(found.owner())
        } else {
            Err(AppError::Refused(ErrorCode::NotFound))
        }
    }

    /// The projects where `person` holds `permission`, for the whole organization read once.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn projects_where(
        &self,
        person: UserId,
        permission: Permission,
    ) -> Result<BTreeSet<ProjectId>, AppError> {
        let shown = self.shown_with_levels(person, None).await?;
        let all: Vec<ProjectId> = shown.tree().projects().collect();
        Ok(shown
            .evaluations_in(&all)
            .into_iter()
            .filter(|(_, held)| held.allows(permission))
            .map(|(project, _)| project)
            .collect())
    }

    /// The name of a key of the agent that a new key takes the place of.
    ///
    /// # Errors
    /// `resource.not-found` when the key is not a key of this agent of the owner.
    pub(crate) async fn renewed_key_name(
        &self,
        owner: AgentOwner,
        agent: AgentId,
        key: AccessKeyId,
    ) -> Result<String, AppError> {
        let keys = self
            .store()
            .keys_of_agent(agent)
            .await
            .map_err(|error| internal::<S>(&error))?;
        let found = keys
            .into_iter()
            .find(|held| held.key.id == key && AgentOwner::of_account(held.key.owner) == owner)
            .ok_or(AppError::Refused(ErrorCode::NotFound))?;
        // The agent itself must still be the person's and not stopped, like for a new key.
        match self.agent_for_a_key(owner, agent).await {
            Ok(_) | Err(AppError::Refused(ErrorCode::InvalidRequest)) => {}
            Err(error) => return Err(error),
        }
        Ok(found.key.name)
    }

    /// Whether agents may work in the organization at all.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn agents_on_in_the_organization(&self) -> Result<bool, AppError> {
        self.kind_on_in_the_organization(ToolCaller::Agent).await
    }

    /// The projects, of those the person sees, where agents are switched off: the nearest value in
    /// the chain of a project decides (its own, else its parent's, up to the organization's), so a
    /// sub-project that is off stays off when the work names its parent, and one that is switched
    /// on again is on below a parent that is off. One read of the values of the projects.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn projects_with_agents_off(
        &self,
        person: UserId,
    ) -> Result<BTreeSet<ProjectId>, AppError> {
        let shown = self.shown_with_levels(person, None).await?;
        self.agents_off_in(&shown).await
    }

    /// The same from a view of the person that is read already.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn agents_off_in(
        &self,
        shown: &crate::projects::Shown,
    ) -> Result<BTreeSet<ProjectId>, AppError> {
        self.projects_with_kind_off(ToolCaller::Agent, shown.tree())
            .await
    }

    /// The most any agent can be given as its limits: the maximums that the organization set.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn agent_maximums(&self) -> Result<AgentLimits, AppError> {
        let layers = self.setting_layers_of(None).await?;
        Ok(AgentLimits {
            changes_a_minute: layers.number(&AGENTS_MAXIMUM_CHANGES_A_MINUTE),
            issues_at_once: layers.number(&AGENTS_MAXIMUM_ISSUES_AT_ONCE),
            attempts_on_one_issue: layers.number(&AGENTS_MAXIMUM_ATTEMPTS_ON_ONE_ISSUE),
        })
    }

    /// The limits a new agent starts with: the defaults of ADR-0029, cut to the maximums that the
    /// organization set.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn starting_limits(&self) -> Result<AgentLimits, AppError> {
        Ok(AgentLimits::default().within(self.agent_maximums().await?))
    }

    /// The agent, if it may have one more key: it must be the owner's, still there, and under the
    /// most keys. What the agent may do is its work (`Narrowing::agent`), so the key itself
    /// narrows nothing more.
    ///
    /// # Errors
    /// `resource.not-found` for an agent that is not the owner's or is stopped,
    /// `request.invalid` when the agent has the most keys.
    pub(crate) async fn agent_for_a_key(
        &self,
        owner: AgentOwner,
        agent: AgentId,
    ) -> Result<Agent, AppError> {
        let found = self
            .store()
            .agent(agent)
            .await
            .map_err(|error| internal::<S>(&error))?
            .filter(|found| found.owner() == owner && found.state != AgentState::Stopped)
            .ok_or(AppError::Refused(ErrorCode::NotFound))?;
        let held = self
            .store()
            .keys_of_agent(agent)
            .await
            .map_err(|error| internal::<S>(&error))?
            .len();
        if held >= MOST_AGENT_KEYS {
            return Err(ErrorCode::InvalidRequest.into());
        }
        Ok(found)
    }
}
