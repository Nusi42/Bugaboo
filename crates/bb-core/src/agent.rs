//! Agents (AI-30, ADR-0029): an account of its own that is not a person. One party is responsible
//! for it: a person, and then it never does more than that person may, narrowed by its work and its
//! limits; or the organization (AUTH-08), and then it does what one role allows in the projects it
//! was given, less what no agent holds.
//!
//! The record holds who is responsible, the state and the limits. What an agent may do is never
//! stored with it: it is evaluated at every request (`bb_policy::Narrowing::agent`).

use jiff::Timestamp;

use crate::id::{AgentId, GroupId, ProjectId, RoleId, UserId};
use crate::personal::Entity;

/// The most agents one person can have (also the most the list of their agents shows).
pub const MOST_AGENTS: usize = 50;

/// The most keys one agent can have at the same time.
pub const MOST_AGENT_KEYS: usize = 20;

/// The most agents one list of *Create several agents*, or one request for agents, makes at once
/// (ADR-0029, amendment M9): each comes with a key, and one change makes them all.
pub const MOST_AGENTS_AT_ONCE: usize = 20;

/// The most changes an agent may make in a minute when nobody chose otherwise (ADR-0029, decision 9).
pub const DEFAULT_CHANGES_A_MINUTE: i64 = 60;
/// The most issues an agent may work on at once when nobody chose otherwise.
pub const DEFAULT_ISSUES_AT_ONCE: i64 = 5;
/// The most attempts on one issue when nobody chose otherwise.
pub const DEFAULT_ATTEMPTS_ON_ONE_ISSUE: i64 = 5;
/// The most changes one import of an agent of the organization makes when nobody chose otherwise
/// (ADR-0029): an import is one run, and its changes do not count against the changes in a minute.
pub const DEFAULT_CHANGES_OF_AN_IMPORT: i64 = 10_000;
/// The most that number can be set to.
pub const MOST_CHANGES_OF_AN_IMPORT: i64 = 1_000_000;

/// The most agents of the organization there can be.
pub const MOST_AGENTS_OF_THE_ORGANIZATION: usize = 50;
/// The most projects the role of an agent of the organization is given in.
pub const MOST_PROJECTS_OF_AN_AGENT: usize = 200;
/// The most groups an agent of the organization is in.
pub const MOST_GROUPS_OF_AN_AGENT: usize = 50;
/// The most characters of what an agent of the organization is for.
pub const MAX_PURPOSE_CHARS: usize = 500;

/// How many days before a key of an agent of the organization runs out the administrators hear of
/// it (ADR-0029).
pub const KEY_NOTICE_DAYS: i64 = 14;

/// Who is responsible for an agent: the one answer to "whose agent is it", which every rule that
/// asks for an agent's person goes by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentOwner {
    /// A person: the agent works for them, on what they hand over to it.
    Person(UserId),
    /// The organization: administrators make it, and no person answers for it (AUTH-08).
    Organization,
}

impl AgentOwner {
    /// The person responsible; none for the organization.
    #[must_use]
    pub const fn person(self) -> Option<UserId> {
        match self {
            Self::Person(person) => Some(person),
            Self::Organization => None,
        }
    }

    /// The owner behind an account that an agent works with: the person, or the organization when
    /// it is the agent's own account.
    #[must_use]
    pub fn of_account(account: UserId) -> Self {
        account.person().map_or(Self::Organization, Self::Person)
    }

    /// Whether whoever acts with this account acts for the organization: the one rule that tells an
    /// agent of the organization from a person and from a person's agent (ADR-0029).
    #[must_use]
    pub fn acts_for_the_organization(account: UserId) -> bool {
        Self::of_account(account) == Self::Organization
    }
}

/// The most issues one request of an agent key can start a change to (M3-F121).
pub const MOST_ISSUES_OF_ONE_CHANGE: usize = 1_000;

words! {
    /// Whether an agent may act.
    pub enum AgentState {
        /// It may work.
        Active => "active",
        /// Its person paused it; its next request is refused until they resume it.
        Paused => "paused",
        /// Stopped by its person or an administrator; it does not work again.
        Stopped => "stopped",
    }
}

crate::words_in_api!(AgentState, "Whether an agent may act.");

impl AgentState {
    /// Where the state stands in the one order of agents: working first, then paused, then
    /// stopped.
    #[must_use]
    pub const fn rank(self) -> i64 {
        match self {
            Self::Active => 0,
            Self::Paused => 1,
            Self::Stopped => 2,
        }
    }
}

words! {
    /// The limits of an agent (ADR-0029, decision 9). Reaching one pauses the agent with a
    /// sentence that names it.
    pub enum LimitKind {
        /// Changes in one minute.
        ChangesAMinute => "changes-a-minute",
        /// Issues it works on at once.
        IssuesAtOnce => "issues-at-once",
        /// Attempts on one issue.
        AttemptsOnOneIssue => "attempts-on-one-issue",
    }
}

crate::words_in_api!(LimitKind, "Which limit of an agent it reached.");

impl LimitKind {
    /// The sentence that says an agent was paused by this limit: *"Fixer paused: 60 changes in a
    /// minute"*.
    #[must_use]
    pub fn sentence(self, agent: &str, limit: i64) -> crate::message::Message {
        use crate::message;
        match self {
            Self::ChangesAMinute => {
                message::agent_paused_changes_a_minute(message::AgentPausedChangesAMinute {
                    agent: &agent,
                    limit,
                })
            }
            Self::IssuesAtOnce => {
                message::agent_paused_issues_at_once(message::AgentPausedIssuesAtOnce {
                    agent: &agent,
                    limit,
                })
            }
            Self::AttemptsOnOneIssue => message::agent_paused_attempts_on_one_issue(
                message::AgentPausedAttemptsOnOneIssue {
                    agent: &agent,
                    limit,
                },
            ),
        }
    }
}

impl AgentLimits {
    /// Whether an agent that holds `held` of the things `kind` counts has room for one more. The one
    /// place that judges a limit of a number of things.
    #[must_use]
    pub fn has_room(&self, kind: LimitKind, held: usize) -> bool {
        i64::try_from(held).unwrap_or(i64::MAX) < self.of(kind)
    }

    /// The number the agent may not pass for `kind`.
    #[must_use]
    pub const fn of(&self, kind: LimitKind) -> i64 {
        match kind {
            LimitKind::ChangesAMinute => self.changes_a_minute,
            LimitKind::IssuesAtOnce => self.issues_at_once,
            LimitKind::AttemptsOnOneIssue => self.attempts_on_one_issue,
        }
    }
}

/// How much an agent may do (ADR-0029, decision 9). Each is at most the organization's maximum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentLimits {
    /// Changes in one minute.
    pub changes_a_minute: i64,
    /// Issues it works on at once.
    pub issues_at_once: i64,
    /// Attempts on one issue.
    pub attempts_on_one_issue: i64,
}

impl Default for AgentLimits {
    fn default() -> Self {
        Self {
            changes_a_minute: DEFAULT_CHANGES_A_MINUTE,
            issues_at_once: DEFAULT_ISSUES_AT_ONCE,
            attempts_on_one_issue: DEFAULT_ATTEMPTS_ON_ONE_ISSUE,
        }
    }
}

impl AgentLimits {
    /// These limits cut to the most the organization allows: each one at most the same one of `most`.
    #[must_use]
    pub fn within(self, most: Self) -> Self {
        Self {
            changes_a_minute: self.changes_a_minute.min(most.changes_a_minute),
            issues_at_once: self.issues_at_once.min(most.issues_at_once),
            attempts_on_one_issue: self.attempts_on_one_issue.min(most.attempts_on_one_issue),
        }
    }

    /// Whether these limits can be given to an agent: each is at least one and at most the same one
    /// of `most` (the one rule for the limits an agent starts with and for a change of them).
    #[must_use]
    pub fn fit_within(&self, most: Self) -> bool {
        self.changes_a_minute >= 1
            && self.issues_at_once >= 1
            && self.attempts_on_one_issue >= 1
            && *self == self.within(most)
    }
}

/// An agent. Every field carries its personal-data mark (ADR-0015).
#[derive(Clone, Debug, PartialEq, Eq, Entity)]
pub struct Agent {
    /// The ID of the agent.
    #[not_personal]
    pub id: AgentId,
    /// The person responsible for it; none when the organization is ([`Agent::owner`]).
    #[personal(category = "identity", basis = "contract")]
    #[person(holder)]
    pub person: Option<UserId>,
    /// What it is for, in a few words: for an agent of the organization.
    #[personal(category = "content", basis = "legitimate_interests")]
    pub purpose: Option<String>,
    /// The role of an agent of the organization, which counts in its projects ([`AgentProject`]).
    #[not_personal]
    pub role: Option<RoleId>,
    /// Its name, unique among the agents of its person, or of the organization.
    #[personal(category = "content", basis = "contract")]
    pub name: String,
    /// Whether it may act.
    #[not_personal]
    pub state: AgentState,
    /// The limit it reached when it was paused; none when its person paused it, or it is not
    /// paused.
    #[not_personal]
    pub paused_for: Option<LimitKind>,
    /// What it may do at most: changes in a minute.
    #[not_personal]
    pub changes_a_minute: i64,
    /// Issues at once.
    #[not_personal]
    pub issues_at_once: i64,
    /// Attempts on one issue.
    #[not_personal]
    pub attempts_on_one_issue: i64,
    /// The most changes one import of it makes, for an agent of the organization.
    #[not_personal]
    pub changes_of_an_import: Option<i64>,
    /// Its person lets it hand issues of its own work over to the person's other agents (ADR-0029,
    /// amendment M9). Off when it is made.
    #[not_personal]
    pub may_hand_over: bool,
    /// Its person lets it undo the runs of its own attempts. Off when it is made.
    #[not_personal]
    pub may_undo: bool,
    /// The person it is handed to, who has not accepted yet (the hand-over of an agent needs the
    /// acceptance of the other person).
    #[personal(category = "identity", basis = "contract")]
    #[person(recipient)]
    pub offered_to: Option<UserId>,
    /// Who made it.
    #[personal(category = "identity", basis = "contract")]
    #[person(author)]
    pub made_by: UserId,
    /// When it was made.
    #[personal(category = "activity", basis = "contract")]
    pub made_at: Timestamp,
    /// Who last changed an agent of the organization; none when nobody has since it was made.
    #[personal(category = "identity", basis = "contract")]
    #[person(actor)]
    pub changed_by: Option<UserId>,
    /// The version of the record, counted up by every change.
    #[not_personal]
    pub version: i64,
}

/// A project the role of an agent of the organization counts in, with its sub-projects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Entity)]
pub struct AgentProject {
    /// The agent.
    #[not_personal]
    pub agent: AgentId,
    /// The project.
    #[not_personal]
    pub project: ProjectId,
}

/// A group an agent of the organization is in: it passes a restriction that names the group, and
/// the roles of the group give it nothing (ADR-0029).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Entity)]
pub struct AgentGroup {
    /// The agent.
    #[not_personal]
    pub agent: AgentId,
    /// The group.
    #[not_personal]
    pub group: GroupId,
}

/// What a person lets their agent do beyond its work (ADR-0029, amendment M9): both off when an
/// agent is made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentSwitches {
    /// *May hand over to my other agents*.
    pub may_hand_over: bool,
    /// *May undo its own runs*.
    pub may_undo: bool,
}

impl Agent {
    /// Who is responsible for it.
    #[must_use]
    pub const fn owner(&self) -> AgentOwner {
        match self.person {
            Some(person) => AgentOwner::Person(person),
            None => AgentOwner::Organization,
        }
    }

    /// The agent, when the organization is responsible for it.
    #[must_use]
    pub fn organizations(self) -> Option<Self> {
        (self.owner() == AgentOwner::Organization).then_some(self)
    }

    /// The account it works with: the one of its person, or its own when the organization is
    /// responsible for it.
    #[must_use]
    pub fn account(&self) -> UserId {
        self.person.unwrap_or_else(|| UserId::of_agent(self.id))
    }

    /// Its switches.
    #[must_use]
    pub const fn switches(&self) -> AgentSwitches {
        AgentSwitches {
            may_hand_over: self.may_hand_over,
            may_undo: self.may_undo,
        }
    }

    /// Its limits.
    #[must_use]
    pub const fn limits(&self) -> AgentLimits {
        AgentLimits {
            changes_a_minute: self.changes_a_minute,
            issues_at_once: self.issues_at_once,
            attempts_on_one_issue: self.attempts_on_one_issue,
        }
    }

    /// Whether it may act now.
    #[must_use]
    pub fn may_act(&self) -> bool {
        self.state == AgentState::Active
    }

    /// Whether it may act now for this person: the one definition of an agent that a hand-over or
    /// a standing rule of the person can give work to.
    #[must_use]
    pub fn works_for(&self, person: UserId) -> bool {
        self.may_act() && self.person == Some(person)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_30_the_limits_start_at_the_numbers_of_the_decision_record() {
        assert_eq!(
            AgentLimits::default(),
            AgentLimits {
                changes_a_minute: 60,
                issues_at_once: 5,
                attempts_on_one_issue: 5
            }
        );
    }
}
