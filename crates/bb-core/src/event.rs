//! Domain events (ADR-0007): the facts every consumer reads.
//!
//! A use case appends one event per change, in the same transaction as the change. History,
//! notifications, webhooks, the security log, the search index and live updates read the same
//! events. An event contains personal data (who did it, what changed), so it carries the marks of
//! ADR-0015 and follows the keep-and-delete rules.

use std::fmt;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::id::{AgentId, EntityId, EventId, UserId};
use crate::personal::Entity;

pub use crate::whose::{Whose, whose};

/// Who did it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Actor {
    /// A person.
    Person(UserId),
    /// An agent and the person responsible for it (AI-30, ADR-0029): the history says *"Fixer,
    /// agent of Ada Brandt"*, or *"Importer, agent of the organization"* when no person is.
    Agent {
        /// The agent.
        agent: AgentId,
        /// The person responsible for it; none for an agent of the organization (AUTH-08).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        person: Option<UserId>,
    },
    /// Bugaboo itself, for example a background job.
    System,
}

impl Actor {
    /// The agent as the actor, working with the rights of `account`: the person responsible for it,
    /// or its own account when it is an agent of the organization, which names no person.
    #[must_use]
    pub fn of_agent(agent: AgentId, account: UserId) -> Self {
        Self::Agent {
            agent,
            person: account.person(),
        }
    }

    /// The person who answers for the change: the person, or the person responsible for the
    /// agent; none for an agent of the organization and for Bugaboo itself. The one place that reads
    /// a person out of an actor.
    #[must_use]
    pub const fn person(self) -> Option<UserId> {
        match self {
            Self::Person(person) => Some(person),
            Self::Agent { person, .. } => person,
            Self::System => None,
        }
    }

    /// The account a reader is told did it: the person who answers for the change, or the account of
    /// an agent of the organization; none for Bugaboo itself.
    #[must_use]
    pub fn account(self) -> Option<UserId> {
        match self {
            Self::Agent {
                agent,
                person: None,
            } => Some(UserId::of_agent(agent)),
            _ => self.person(),
        }
    }

    /// The person who did it as themselves: not the person responsible for an agent that did it
    /// (that person still hears of what the agent did), and none for Bugaboo itself.
    #[must_use]
    pub const fn person_themselves(self) -> Option<UserId> {
        match self {
            Self::Person(person) => Some(person),
            Self::Agent { .. } | Self::System => None,
        }
    }

    /// The agent, if an agent did it.
    #[must_use]
    pub const fn agent(self) -> Option<AgentId> {
        match self {
            Self::Agent { agent, .. } => Some(agent),
            Self::Person(_) | Self::System => None,
        }
    }
}

words! {
    /// Where the change came from.
    pub enum Channel {
        /// The browser app.
        Ui => "ui",
        /// The API, called by a script or app.
        Api => "api",
        /// An outside AI app connected through MCP.
        Mcp => "mcp",
        /// The built-in assistant.
        Assistant => "assistant",
        /// The API or MCP, called by a program that works as an agent of the organization and says
        /// that AI wrote what it sends (ADR-0029).
        AiProgram => "ai",
        /// Bugaboo itself.
        System => "system",
    }
}

/// The text is not the name of a kind of record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidKind;

impl fmt::Display for InvalidKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(
            "a kind of record is lower-case words joined by underscores, like time_entry",
        )
    }
}

impl std::error::Error for InvalidKind {}

/// The kind of a record, like `issue` or `time_entry`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct EntityKind(String);

impl EntityKind {
    /// The kind named `name`.
    ///
    /// # Errors
    /// Fails unless `name` is lower-case words joined by single underscores.
    pub fn new(name: &str) -> Result<Self, InvalidKind> {
        let plain = name.starts_with(|c: char| c.is_ascii_lowercase())
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            && !name.contains("__")
            && !name.ends_with('_');
        if plain {
            Ok(Self(name.to_owned()))
        } else {
            Err(InvalidKind)
        }
    }

    /// The name of the kind.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for EntityKind {
    type Error = InvalidKind;

    fn try_from(name: String) -> Result<Self, InvalidKind> {
        Self::new(&name)
    }
}

impl From<EntityKind> for String {
    fn from(kind: EntityKind) -> Self {
        kind.0
    }
}

words! {
    /// The kinds of record the use cases write events and security-log entries about. The word
    /// is the [`EntityKind`] that is stored, so a kind is spelled once and a misspelling does not
    /// compile.
    pub enum RecordKind {
        /// An access key.
        AccessKey => "access_key",
        /// An agent (AI-30).
        Agent => "agent",
        /// The work on one issue that was handed to an agent (AI-33).
        AgentWork => "agent_work",
        /// Issues handed to an agent (AI-31).
        HandOver => "hand_over",
        /// A saved search an agent works on (AI-32).
        StandingRule => "standing_rule",
        /// A file added to an issue or a comment (ATT-01).
        Attachment => "attachment",
        /// The virus check of an attachment's content, or of the files that wait for it
        /// (ATT-05).
        FileCheck => "file_check",
        /// One run of a change to many issues (ISS-09).
        ChangeRun => "change_run",
        /// An own field (CF-01).
        Field => "field",
        /// One row of *Who has which role*.
        Assignment => "assignment",
        /// A comment on an issue.
        Comment => "comment",
        /// A file of *Download my data* (PRIV-03).
        DataExport => "data_export",
        /// A request for agents of a program (ADR-0029, amendment M9).
        AgentRequest => "agent_request",
        /// Who follows an issue (the record is the issue).
        Follower => "follower",
        /// A group of people.
        Group => "group",
        /// An invitation.
        Invitation => "invitation",
        /// An issue.
        Issue => "issue",
        /// An issue type.
        IssueType => "issue_type",
        /// A label of the organization's list (TAG-02).
        Label => "label",
        /// A group of labels (TAG-02).
        LabelGroup => "label_group",
        /// An AI app that registered itself (AI-22).
        OAuthClient => "oauth_client",
        /// What a person allowed an AI app, listed as *Connected apps* (AI-22).
        ConnectedApp => "connected_app",
        /// A passkey.
        Passkey => "passkey",
        /// A person.
        Person => "person",
        /// The pins of a person; the record is the person (CFG-05).
        Pin => "pin",
        /// A project.
        Project => "project",
        /// One relation between two issues.
        Relation => "relation",
        /// A release of a project (ISS-08).
        Release => "release",
        /// A folder of a project's documents (DOC-01).
        DocumentFolder => "document_folder",
        /// A document of a project, a page or a file (DOC-01).
        Document => "document",
        /// Who follows a document (the record is the document, ISS-07).
        DocumentFollower => "document_follower",
        /// A ready-made page of the organization (DOC-06).
        ReadyMadePage => "ready_made_page",
        /// A layout of the issue page or the new-issue form (CFG-01).
        Layout => "layout",
        /// A kind of relation.
        RelationKind => "relation_kind",
        /// A workflow: the statuses and the status changes of issue types (WF-01).
        Workflow => "workflow",
        /// A role.
        Role => "role",
        /// A saved search (QRY-06).
        SavedSearch => "saved_search",
        /// A dashboard (CFG-03).
        Dashboard => "dashboard",
        /// An e-mailed search (QRY-07).
        SearchMail => "search_mail",
        /// A sign-in session.
        Session => "session",
        /// A setting.
        Setting => "setting",
        /// The setup code of the first start.
        SetupCode => "setup_code",
        /// The making of the starting roles.
        StartingRoles => "starting_roles",
        /// A tag (TAG-01).
        Tag => "tag",
        /// An own theme, for everyone or personal (THM-04).
        Theme => "theme",
        /// A time entry (TIME-01, TIME-02).
        TimeEntry => "time_entry",
        /// The timer of a person (TIME-01); the record is the person.
        Timer => "timer",
        /// The making of the starter fields of time entries (TIME-13).
        StarterFields => "starter_fields",
        /// A work day of a person (TIME-08).
        WorkDay => "work_day",
        /// An away time of a person (PLAN-11).
        AwayTime => "away_time",
        /// The usual work days and work hours of a person; the record is the person (PLAN-11). The
        /// daily job that deletes old away times writes its event about the record
        /// `"away-times-job"`, which is not a person ([`whose`] says *the person*, and no person has
        /// that ID).
        WorkTimes => "work_times",
        /// The share of a person in a project; the record is the person (PLAN-15).
        Share => "share",
    }
}

impl From<RecordKind> for EntityKind {
    fn from(kind: RecordKind) -> Self {
        // Every word of `RecordKind` is a valid name (a test checks it).
        Self(kind.code().to_owned())
    }
}

/// The record an event is about.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EntityRef {
    /// What kind of record it is.
    pub kind: EntityKind,
    /// Which one.
    pub id: EntityId,
}

// A kind name and an ID of a record: no personal data of their own (see `EntityId`).
impl crate::personal::NotPersonal for EntityKind {}
impl crate::personal::NotPersonal for EntityRef {}

/// One field that changed, with its value before and after. `None` means the field had no value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldChange {
    /// The name of the field.
    pub field: String,
    /// The value before the change.
    pub before: Option<serde_json::Value>,
    /// The value after the change.
    pub after: Option<serde_json::Value>,
}

/// What happened, to whom, by whom, and why (ADR-0007).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Entity)]
pub struct DomainEvent {
    /// The ID of the event.
    #[not_personal]
    pub id: EventId,
    /// When it happened. For a timer, a time entry or a work day it is when a person started,
    /// stopped or changed the record of their work (ADR-0035), so it is time at work there.
    #[not_personal]
    #[personal_for(kind = "time_entry", category = "employee_time", basis = "contract")]
    #[personal_for(kind = "timer", category = "employee_time", basis = "contract")]
    #[personal_for(
        kind = "work_day",
        category = "employee_time",
        basis = "legal_obligation"
    )]
    pub time: Timestamp,
    /// Who did it.
    #[personal(category = "activity", basis = "legitimate_interests")]
    #[person(actor)]
    pub actor: Actor,
    /// Where the change came from.
    #[not_personal]
    pub channel: Channel,
    /// The record it is about.
    #[not_personal]
    #[person_for(record, link = "subject")]
    pub entity: EntityRef,
    /// The fields that changed. They can hold anything a person typed, but never credentials,
    /// password hashes or secrets: use cases leave those fields out of the changes (review).
    #[personal(category = "content", basis = "legitimate_interests")]
    #[personal_for(kind = "time_entry", category = "employee_time", basis = "contract")]
    #[personal_for(kind = "timer", category = "employee_time", basis = "contract")]
    #[personal_for(
        kind = "work_day",
        category = "employee_time",
        basis = "legal_obligation"
    )]
    #[person_in_changes]
    pub changes: Vec<FieldChange>,
    /// Why, when the person said so; for a change a job made as the person, the item of the job
    /// (a change to many issues, `ManyChangeRun::item_reason`). For a work day it is the reason of
    /// the change of a past day or of another person's day, kept with the old times (ADR-0035,
    /// decision 7).
    #[personal(category = "content", basis = "legitimate_interests")]
    #[personal_for(
        kind = "work_day",
        category = "employee_time",
        basis = "legal_obligation"
    )]
    pub reason: Option<String>,
    /// The run (AI-38) the change belongs to: an event made inside a session of an AI app, an
    /// attempt of an agent or a change to many issues carries it. Set by the one event maker of
    /// the context; an event outside a run has none.
    #[not_personal]
    pub run: Option<crate::id::RunId>,
}

impl DomainEvent {
    /// Whether the event counted the version of its record up (it holds the change `version`).
    /// Events about a lock, a member of a group or a level do not.
    #[must_use]
    pub fn counted_version(&self) -> bool {
        self.changes
            .iter()
            .any(|change| change.field == crate::version::FIELD)
    }

    /// The version the record had after the event, when the event counted it up.
    #[must_use]
    pub fn version_after(&self) -> Option<i64> {
        self.changes
            .iter()
            .find(|change| change.field == crate::version::FIELD)?
            .after
            .as_ref()?
            .as_i64()
    }

    /// Whether the event changed `field` and left its record at a version after `version`.
    #[must_use]
    pub fn changes_field_after(&self, field: &str, version: i64) -> bool {
        self.version_after().is_some_and(|after| after > version)
            && self.changes.iter().any(|change| change.field == field)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::id::SequentialIds;
    use crate::personal::{Category, FieldMark, Personal};

    fn sample() -> DomainEvent {
        let mut ids = SequentialIds::default();
        DomainEvent {
            id: EventId::generate(&mut ids).unwrap(),
            time: "2026-10-04T08:30:00Z".parse().unwrap(),
            actor: Actor::Person(UserId::generate(&mut ids)),
            channel: Channel::Ui,
            entity: EntityRef {
                kind: EntityKind::new("issue").unwrap(),
                id: UserId::generate(&mut ids).into(),
            },
            changes: vec![FieldChange {
                field: "status".to_owned(),
                before: Some(json!("Open")),
                after: Some(json!("Fixing")),
            }],
            reason: Some("Started work".to_owned()),
            run: None,
        }
    }

    #[test]
    fn an_event_survives_json() {
        let event = sample();
        let json = serde_json::to_string(&event).unwrap();
        assert_eq!(serde_json::from_str::<DomainEvent>(&json).unwrap(), event);
    }

    #[test]
    fn the_version_after_is_the_one_the_event_counted_up_to() {
        let mut event = sample();
        assert_eq!(event.version_after(), None);
        assert!(!event.counted_version());
        event.changes.push(FieldChange {
            field: crate::version::FIELD.to_owned(),
            before: Some(json!(3)),
            after: Some(json!(4)),
        });
        assert_eq!(event.version_after(), Some(4));
        assert!(event.counted_version());
        assert!(event.changes_field_after("status", 3));
        assert!(!event.changes_field_after("status", 4));
        assert!(!event.changes_field_after("title", 3));
    }

    #[test]
    fn every_kind_of_record_is_a_valid_name_for_an_entity_kind() {
        for kind in RecordKind::ALL {
            assert_eq!(
                EntityKind::new(kind.code()).as_ref(),
                Ok(&EntityKind::from(*kind))
            );
        }
    }

    #[test]
    fn channels_are_written_as_their_codes() {
        for channel in Channel::ALL {
            assert_eq!(
                serde_json::to_value(channel).unwrap(),
                json!(channel.code())
            );
        }
    }

    #[test]
    fn actor_is_tagged_so_a_system_event_has_no_person() {
        assert_eq!(
            serde_json::to_value(Actor::System).unwrap(),
            json!({"kind": "system"})
        );
        let person = UserId::generate(&mut SequentialIds::default());
        assert_eq!(
            serde_json::to_value(Actor::Person(person)).unwrap(),
            json!({"kind": "person", "id": person.to_string()})
        );
    }

    #[test]
    fn ai_30_an_agent_actor_names_the_agent_and_its_person() {
        let mut ids = SequentialIds::default();
        let (agent, person) = (AgentId::generate(&mut ids), UserId::generate(&mut ids));
        let actor = Actor::of_agent(agent, person);
        let json = serde_json::to_value(actor).unwrap();
        assert_eq!(
            json,
            json!({"kind": "agent", "id": {"agent": agent.to_string(), "person": person.to_string()}})
        );
        assert_eq!(serde_json::from_value::<Actor>(json).unwrap(), actor);
        assert_eq!(actor.person(), Some(person));
        assert_eq!(Actor::System.person(), None);
    }

    #[test]
    fn auth_08_the_actor_of_an_agent_of_the_organization_names_no_person() {
        let agent = AgentId::generate(&mut SequentialIds::default());
        let actor = Actor::of_agent(agent, UserId::of_agent(agent));
        let json = serde_json::to_value(actor).unwrap();
        assert_eq!(
            json,
            json!({"kind": "agent", "id": {"agent": agent.to_string()}})
        );
        assert_eq!(serde_json::from_value::<Actor>(json).unwrap(), actor);
        assert_eq!(actor.person(), None);
        assert_eq!(actor.agent(), Some(agent));
    }

    #[test]
    fn kinds_are_lower_case_words() {
        assert!(EntityKind::new("time_entry").is_ok());
        for bad in ["", "Issue", "time__entry", "time_", "time entry", "1issue"] {
            assert_eq!(EntityKind::new(bad), Err(InvalidKind), "{bad}");
        }
        assert!(serde_json::from_str::<EntityKind>("\"Not Valid\"").is_err());
    }

    #[test]
    fn priv_02_actor_and_changes_carry_personal_data_marks() {
        let marks = <DomainEvent as Entity>::MARKS;
        let personal: Vec<&str> = marks
            .fields()
            .iter()
            .filter(|field| matches!(field.personal_data(), Personal::Yes { .. }))
            .map(FieldMark::name)
            .collect();
        assert_eq!(personal, ["actor", "changes", "reason"]);
        let actor = marks
            .fields()
            .iter()
            .find(|field| field.name() == "actor")
            .unwrap();
        assert!(matches!(
            actor.personal_data(),
            Personal::Yes {
                category: Category::Activity,
                ..
            }
        ));
    }
}
