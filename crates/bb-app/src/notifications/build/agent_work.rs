//! The notifications of agent work (ADR-0033, amendment M7): a question, a plan that waits, a
//! result ready for review, an agent that gave up, an agent that was stopped and a standing rule
//! that runs out soon. A part of the reader of the outbox, kept apart so the reader stays small.
//!
//! The responsible person and the person who handed the issue over hear of the first four; the
//! reader skips an issue a person no longer sees like any other (decision 2).

use bb_core::agent_records::GivingState;
use bb_core::agent_work::{AgentWorkState, ReviewAnswer};
use bb_core::event::DomainEvent;
use bb_core::id::{AgentId, AgentWorkId, HandOverId, IssueId, StandingRuleId};
use bb_core::notification::{NotificationKind, Once};

use super::files::plain;
use super::{Hears, Keeps, Round, Subject};
use crate::agent_work::{event_member, waiting_for};
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::event_members::text_set;
use crate::member::agent as member;

/// The kind a new state of agent work is told as, if it is told at all.
fn kind_of(state: &str, waiting: Option<&str>) -> Option<NotificationKind> {
    match (AgentWorkState::from_code(state)?, waiting) {
        (AgentWorkState::WaitingForYou, Some(waiting_for::PLAN)) => {
            Some(NotificationKind::PlanWaits)
        }
        (AgentWorkState::WaitingForYou, _) => Some(NotificationKind::AgentAsks),
        (AgentWorkState::ReadyForReview, _) => Some(NotificationKind::ReadyForReview),
        (AgentWorkState::AgentGaveUp, _) => Some(NotificationKind::AgentGaveUp),
        _ => None,
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// A change of the state of the work on an issue: the people who answer for it hear of what
    /// waits for them.
    pub(super) async fn agent_work_event(
        &self,
        round: &mut Round,
        event: &DomainEvent,
    ) -> Result<(), AppError> {
        self.note_room_of_work(round, event).await?;
        let Some(state) = text_set(&event.changes, event_member::WORK_STATE) else {
            return Ok(());
        };
        let waiting = text_set(&event.changes, event_member::WAITING_FOR);
        let Some(kind) = kind_of(state, waiting) else {
            return Ok(());
        };
        let Ok(work) = AgentWorkId::from_bytes(event.entity.id.to_bytes()) else {
            return Ok(());
        };
        let failed = |error| internal::<S>(&error);
        let Some(issue_id) = text_set(&event.changes, event_member::ISSUE)
            .and_then(|text| text.parse::<IssueId>().ok())
        else {
            return Ok(());
        };
        let Some(issue) = self.store().issue(issue_id).await.map_err(failed)? else {
            return Ok(());
        };
        let people = self.store().people_of_work(work).await.map_err(failed)?;
        let subject = Subject {
            event,
            issue: Some(&issue),
            record: Some(event.entity.id),
            keeps: Keeps::Nothing,
            document: None,
        };
        let hears = people
            .into_iter()
            .map(|person| Hears {
                person,
                kinds: vec![Some(kind)],
                follows: false,
                once: Once::Event(event.id),
            })
            .collect();
        self.deliver(round, &subject, hears).await
    }

    /// An agent was stopped, by its person, by an administrator, or because its person lost access,
    /// or paused because it reached a limit: the person responsible for it hears of it. A pause by
    /// the person themselves is not news to them. The administrators hear when an agent of the
    /// organization reached a limit and before a key of one runs out (ADR-0029).
    pub(super) async fn agent_event(
        &self,
        round: &mut Round,
        event: &DomainEvent,
    ) -> Result<(), AppError> {
        if let Ok(agent) = AgentId::from_bytes(event.entity.id.to_bytes())
            && text_set(&event.changes, event_member::WORK_STATE)
                == Some(AgentWorkState::Stopped.code())
        {
            self.note_room_of(round, agent).await?;
        }
        let stopped = text_set(&event.changes, "state")
            == Some(bb_core::agent::AgentState::Stopped.code())
            || text_set(&event.changes, event_member::WORK_STATE)
                == Some(AgentWorkState::Stopped.code())
            || text_set(&event.changes, event_member::PAUSED_FOR).is_some();
        if text_set(&event.changes, member::KEY_RUNS_OUT).is_some() {
            let hears =
                Box::pin(self.administrators_hear(NotificationKind::AgentKeyRunsOutSoon, event))
                    .await?;
            return self.deliver(round, &plain(event), hears).await;
        }
        if !stopped {
            return Ok(());
        }
        let Ok(agent) = AgentId::from_bytes(event.entity.id.to_bytes()) else {
            return Ok(());
        };
        let Some(found) = self
            .store()
            .agent(agent)
            .await
            .map_err(|error| internal::<S>(&error))?
        else {
            return Ok(());
        };
        let hears = match found.person {
            Some(person) => vec![Hears {
                person,
                kinds: vec![Some(NotificationKind::AgentStopped)],
                follows: false,
                once: Once::Event(event.id),
            }],
            // No person answers for an agent of the organization: the administrators hear when a
            // limit paused it. That one of them stopped it is no news to them.
            None if text_set(&event.changes, event_member::PAUSED_FOR).is_some() => {
                Box::pin(self.administrators_hear(NotificationKind::OrganizationAgentPaused, event))
                    .await?
            }
            None => Vec::new(),
        };
        self.deliver(round, &plain(event), hears).await
    }

    /// A hand-over ended, by a person, by its end or with its last piece of work: its agent has
    /// room, so the rules of the agent that hand over look again.
    pub(super) async fn hand_over_event(
        &self,
        round: &mut Round,
        event: &DomainEvent,
    ) -> Result<(), AppError> {
        if text_set(&event.changes, event_member::STATE) != Some(GivingState::Ended.code()) {
            return Ok(());
        }
        let Ok(id) = HandOverId::from_bytes(event.entity.id.to_bytes()) else {
            return Ok(());
        };
        if let Some(found) = self
            .store()
            .hand_over(id)
            .await
            .map_err(|error| internal::<S>(&error))?
        {
            self.note_room_of(round, found.agent).await?;
        }
        Ok(())
    }

    /// Work ended: stopped, given up, reviewed to its end or accepted by itself. The agent has
    /// room, so the rules of the agent that hand over look again.
    async fn note_room_of_work(
        &self,
        round: &mut Round,
        event: &DomainEvent,
    ) -> Result<(), AppError> {
        let state =
            text_set(&event.changes, event_member::WORK_STATE).and_then(AgentWorkState::from_code);
        let reviewed = text_set(&event.changes, event_member::REVIEW)
            .and_then(ReviewAnswer::from_code)
            .is_some_and(|answer| answer != ReviewAnswer::SendBack);
        let accepted = event
            .changes
            .iter()
            .any(|change| change.field == event_member::ACCEPTED_BY_ITSELF);
        let ended = matches!(
            state,
            Some(AgentWorkState::Stopped | AgentWorkState::AgentGaveUp)
        );
        if !(ended || reviewed || accepted) {
            return Ok(());
        }
        let Ok(id) = AgentWorkId::from_bytes(event.entity.id.to_bytes()) else {
            return Ok(());
        };
        if let Some(work) = self
            .store()
            .issue_work(id)
            .await
            .map_err(|error| internal::<S>(&error))?
        {
            self.note_room_of(round, work.agent).await?;
        }
        Ok(())
    }

    /// Remembers the projects where a rule of the agent hands over what it finds, so the job of the
    /// matches is queued for them after the round: the issues that waited for room are handed over
    /// then (ADR-0029, amendment M7, WP-14).
    async fn note_room_of(&self, round: &mut Round, agent: AgentId) -> Result<(), AppError> {
        let projects = self
            .store()
            .hand_over_rule_projects(agent, self.now())
            .await
            .map_err(|error| internal::<S>(&error))?;
        round.rule_projects.extend(projects);
        Ok(())
    }

    /// Three days before a standing rule runs out its person is told, once.
    pub(super) async fn standing_rule_event(
        &self,
        round: &mut Round,
        event: &DomainEvent,
    ) -> Result<(), AppError> {
        if text_set(&event.changes, event_member::STATE) != Some(event_member::ABOUT_TO_RUN_OUT) {
            return Ok(());
        }
        let Ok(rule) = StandingRuleId::from_bytes(event.entity.id.to_bytes()) else {
            return Ok(());
        };
        let Some(found) = self
            .store()
            .standing_rule(rule)
            .await
            .map_err(|error| internal::<S>(&error))?
        else {
            return Ok(());
        };
        let subject = Subject {
            event,
            issue: None,
            record: Some(event.entity.id),
            keeps: Keeps::Nothing,
            document: None,
        };
        let hears = vec![Hears {
            person: found.person,
            kinds: vec![Some(NotificationKind::RuleRunsOutSoon)],
            follows: false,
            once: Once::Event(event.id),
        }];
        self.deliver(round, &subject, hears).await
    }

    /// An issue changed: remembers the projects, of the project it is in and above, where a
    /// standing rule works, so the job of the matches is queued for them after the round.
    pub(super) async fn note_projects_with_rules(
        &self,
        round: &mut Round,
        issue: &bb_core::issue::Issue,
    ) -> Result<(), AppError> {
        if round.rule_scope.is_none() {
            let rules = self
                .store()
                .open_rules()
                .await
                .map_err(|error| internal::<S>(&error))?;
            round.rule_scope = Some(rules.into_iter().map(|rule| rule.project).collect());
        }
        let scope = round.rule_scope.clone().unwrap_or_default();
        if scope.is_empty() {
            return Ok(());
        }
        for project in self.chain_of(issue.project).await? {
            if scope.contains(&project) {
                round.rule_projects.insert(project);
            }
        }
        Ok(())
    }

    /// Queues the job that writes down what newly comes under the rules of each project.
    pub(super) async fn queue_rule_matches(
        &self,
        projects: &std::collections::BTreeSet<bb_core::id::ProjectId>,
    ) -> Result<(), AppError> {
        for project in projects {
            let job = self.queued(
                crate::jobs::JobKind::RuleMatches,
                serde_json::json!({ crate::agent_work::job_payload::PROJECT: project.to_string() }),
                self.now(),
            )?;
            self.store()
                .queue_job(job.id, &job.kind, &job.payload, job.run_at, self.now())
                .await
                .map_err(|error| internal::<S>(&error))?;
        }
        Ok(())
    }
}
