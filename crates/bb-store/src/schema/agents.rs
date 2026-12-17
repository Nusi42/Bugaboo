//! The table of agents (AI-30, ADR-0029).

use super::{Iden, StoredTable};

/// The agents of people.
#[derive(Clone, Copy, Iden)]
pub(crate) enum AgentRow {
    #[iden = "agent"]
    Table,
    Id,
    Person,
    Name,
    State,
    PausedFor,
    ChangesAMinute,
    IssuesAtOnce,
    AttemptsOnOneIssue,
    MayHandOver,
    MayUndo,
    OfferedTo,
    MadeBy,
    MadeAt,
    Purpose,
    Role,
    ChangesOfAnImport,
    ChangedBy,
    Version,
}

/// Where the role of an agent of the organization counts.
#[derive(Clone, Copy, Iden)]
pub(crate) enum AgentProjectRow {
    #[iden = "agent_project"]
    Table,
    Agent,
    Project,
}

/// The groups of an agent of the organization, which let it pass a restriction.
#[derive(Clone, Copy, Iden)]
pub(crate) enum AgentGroupRow {
    #[iden = "agent_group"]
    Table,
    Agent,
    Group,
}

stored_tables! {
    AgentRow => bb_core::agent::Agent {
        Id => id,
        Person => person,
        Name => name,
        State => state,
        PausedFor => paused_for,
        ChangesAMinute => changes_a_minute,
        IssuesAtOnce => issues_at_once,
        AttemptsOnOneIssue => attempts_on_one_issue,
        MayHandOver => may_hand_over,
        MayUndo => may_undo,
        OfferedTo => offered_to,
        MadeBy => made_by,
        MadeAt => made_at,
        Purpose => purpose,
        Role => role,
        ChangesOfAnImport => changes_of_an_import,
        ChangedBy => changed_by,
        Version => version,
    },
    AgentProjectRow => bb_core::agent::AgentProject {
        Agent => agent,
        Project => project,
    },
    AgentGroupRow => bb_core::agent::AgentGroup {
        Agent => agent,
        Group => group,
    },
}
