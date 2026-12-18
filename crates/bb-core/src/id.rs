//! IDs: one newtype per kind of record (ADR-0021, coding-standards §3). Records are `UUIDv7`
//! inside, so they sort by creation time; a person's ID is a random `UUIDv4`, so it says nothing
//! about when the account was made (ADR-0015, amendment M1). An agent of the organization acts with
//! an account of its own, whose ID is a `UUIDv8` made from the ID of the agent, so no person can
//! have it ([`UserId::of_agent`], ADR-0029).
//!
//! No ID is made from the clock or the system's randomness here: this crate does no I/O and builds
//! for WebAssembly (ARCH-WASM). The caller passes the time and the random bytes, usually through an
//! [`IdSource`]. The UUID itself never appears in a public signature, so an ID of one kind cannot
//! be passed where another is expected. The readable issue ID (`WEB-K7Q2X`) is a different thing
//! and comes with the issues in M3.

use std::fmt;
use std::str::FromStr;

use jiff::Timestamp;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::{Builder, Uuid};

/// The UUID version of an ID that sorts by its creation time.
const ORDERED: usize = 7;

/// The UUID version of an ID that is fully random.
const RANDOM: usize = 4;

/// The UUID version of the ID of the account of an agent of the organization.
const ACCOUNT_OF_AN_AGENT: usize = 8;

/// Any version (for `EntityId`, which names records of every kind).
const ANY_VERSION: &[usize] = &[];

/// These bytes with their UUID version set to `version`: the version is the upper half of the
/// seventh byte. A version is below 16, so its lowest byte holds it whole.
const fn with_version(mut bytes: [u8; 16], version: usize) -> [u8; 16] {
    bytes[6] = (bytes[6] & 0x0F) | ((version.to_le_bytes()[0] & 0x0F) << 4);
    bytes
}

/// Why a text, a byte string or a moment is not usable for an ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdError {
    /// The text is not a UUID in the usual form (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`).
    NotAnId,
    /// It is a UUID, but not the version this kind of ID uses.
    WrongVersion,
    /// The moment is before 1970 and cannot be part of a time-ordered ID.
    BadTime,
}

impl fmt::Display for IdError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::NotAnId => {
                "not an ID: expected 36 characters, like 0190f4c2-7a3e-7c1d-9b52-3d6e8f1a2b4c"
            }
            Self::WrongVersion => "not an ID of this kind: the UUID version is wrong",
            Self::BadTime => "an ID cannot be made for a moment before 1970",
        })
    }
}

impl std::error::Error for IdError {}

/// Where new IDs get their time and randomness. The server's context implements it with the real
/// clock and a secure random source (WP-05); this crate only knows the shape.
pub trait IdSource {
    /// The current moment.
    fn now(&mut self) -> Timestamp;

    /// 16 secure random bytes. Every call gives new ones.
    fn random(&mut self) -> [u8; 16];
}

/// A predictable [`IdSource`] for tests and in-memory fakes: it counts up and is not random, so
/// it must never make IDs in production. It exists only in this crate's own tests and behind the
/// `fake-ids` feature, which only `[dev-dependencies]` switch on.
#[cfg(any(test, feature = "fake-ids"))]
#[derive(Clone, Debug, Default)]
pub struct SequentialIds {
    counter: u64,
}

#[cfg(any(test, feature = "fake-ids"))]
impl SequentialIds {
    /// The first moment it hands out: 2026-01-01T00:00:00Z.
    const START_MILLIS: i64 = 1_767_225_600_000;
}

#[cfg(any(test, feature = "fake-ids"))]
impl SequentialIds {
    /// `N` things made one after another with `make` (`|ids| ProjectId::generate(ids)`), for the
    /// tests that need a handful of IDs of a kind.
    pub fn create<const N: usize, T>(&mut self, mut create: impl FnMut(&mut Self) -> T) -> [T; N] {
        std::array::from_fn(|_| create(self))
    }
}

#[cfg(any(test, feature = "fake-ids"))]
impl IdSource for SequentialIds {
    fn now(&mut self) -> Timestamp {
        self.counter += 1;
        let offset = i64::try_from(self.counter).unwrap_or(i64::MAX);
        Timestamp::from_millisecond(Self::START_MILLIS.saturating_add(offset)).unwrap_or_default()
    }

    fn random(&mut self) -> [u8; 16] {
        self.counter += 1;
        let mut bytes = [0xA5; 16];
        bytes[8..].copy_from_slice(&self.counter.to_be_bytes());
        bytes
    }
}

/// Reads the one spelling IDs have. `Uuid::try_parse` alone would also take braces, URNs and
/// the form without hyphens.
fn parse(text: &str, versions: &[usize]) -> Result<Uuid, IdError> {
    if text.len() != 36 {
        return Err(IdError::NotAnId);
    }
    check(
        Uuid::try_parse(text).map_err(|_| IdError::NotAnId)?,
        versions,
    )
}

/// The UUID when it is of one of the `versions` a kind of ID uses; none named is any version.
fn check(uuid: Uuid, versions: &[usize]) -> Result<Uuid, IdError> {
    if versions.is_empty() || versions.contains(&uuid.get_version_num()) {
        Ok(uuid)
    } else {
        Err(IdError::WrongVersion)
    }
}

/// The methods every ID has, whatever its UUID versions.
macro_rules! id_common {
    ($name:ident, $versions:expr) => {
        impl crate::plain::sealed::Sealed for $name {}
        impl crate::plain::Plain for $name {}

        impl $name {
            /// The ID with these 16 bytes, as stored.
            ///
            /// # Errors
            /// Fails when the bytes are not a UUID of the version this kind of ID uses.
            pub fn from_bytes(bytes: [u8; 16]) -> Result<Self, IdError> {
                check(Uuid::from_bytes(bytes), $versions).map(Self)
            }

            /// The 16 bytes of this ID, as stored.
            #[must_use]
            pub const fn to_bytes(self) -> [u8; 16] {
                *self.0.as_bytes()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0.hyphenated(), formatter)
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(formatter, "{}({})", stringify!($name), self.0.hyphenated())
            }
        }

        impl FromStr for $name {
            type Err = IdError;

            fn from_str(text: &str) -> Result<Self, IdError> {
                parse(text, $versions).map(Self)
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
                text.parse().map_err(serde::de::Error::custom)
            }
        }
    };
}

/// An ID that sorts by creation time (`UUIDv7`).
macro_rules! define_ordered_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Uuid);

        id_common!($name, &[ORDERED]);

        impl crate::personal::NotPersonal for $name {}

        impl $name {
            /// An ID made at `time` from 10 random bytes.
            ///
            /// # Errors
            /// Fails for a moment before 1970.
            pub fn from_parts(time: Timestamp, random: [u8; 10]) -> Result<Self, IdError> {
                let millis = u64::try_from(time.as_millisecond()).map_err(|_| IdError::BadTime)?;
                Ok(Self(Builder::from_unix_timestamp_millis(millis, &random).into_uuid()))
            }

            /// A new ID, with time and randomness from `source`.
            ///
            /// # Errors
            /// Fails when the source gives a moment before 1970.
            pub fn generate(source: &mut impl IdSource) -> Result<Self, IdError> {
                let time = source.now();
                let mut random = [0; 10];
                random.copy_from_slice(&source.random()[..10]);
                Self::from_parts(time, random)
            }

            /// When the ID was made, in milliseconds since 1970.
            #[must_use]
            pub fn created_at_millis(self) -> u64 {
                self.0.get_timestamp().map_or(0, |timestamp| {
                    let (seconds, nanos) = timestamp.to_unix();
                    seconds * 1000 + u64::from(nanos / 1_000_000)
                })
            }
        }
    };
}

/// An ID that is fully random (`UUIDv4`) and so carries no time.
macro_rules! define_random_id {
    ($(#[$doc:meta])* $name:ident) => {
        define_random_id! { $(#[$doc])* $name, &[RANDOM] }
    };
    ($(#[$doc:meta])* $name:ident, $versions:expr) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Uuid);

        id_common!($name, $versions);

        impl $name {
            /// The ID made from 16 random bytes (6 bits are fixed by the UUID format).
            #[must_use]
            pub fn from_random(random: [u8; 16]) -> Self {
                Self(Builder::from_random_bytes(random).into_uuid())
            }

            /// A new ID, with randomness from `source`.
            #[must_use]
            pub fn generate(source: &mut impl IdSource) -> Self {
                Self::from_random(source.random())
            }
        }
    };
}

define_random_id! {
    /// The ID of an account: of a person, fully random, so it does not reveal when the account was
    /// made; or of an agent of the organization, which no person answers for (ADR-0029).
    UserId, &[RANDOM, ACCOUNT_OF_AN_AGENT]
}

impl UserId {
    /// The account of an agent of the organization: the one way its ID is made. It stands where a
    /// record names who did something, and nobody has signed up with it, so a place that does not
    /// know agents finds no person there.
    #[must_use]
    pub const fn of_agent(agent: AgentId) -> Self {
        Self(Uuid::from_bytes(with_version(
            agent.to_bytes(),
            ACCOUNT_OF_AN_AGENT,
        )))
    }

    /// The agent of the organization whose account this is; none for a person.
    #[must_use]
    pub fn agent(self) -> Option<AgentId> {
        if self.0.get_version_num() != ACCOUNT_OF_AN_AGENT {
            return None;
        }
        AgentId::from_bytes(with_version(self.to_bytes(), RANDOM)).ok()
    }

    /// The person whose account this is; none for an agent of the organization.
    #[must_use]
    pub fn person(self) -> Option<Self> {
        self.agent().is_none().then_some(self)
    }
}

/// The one schema of an ID of a person in the API description, which `bb-api` marks.
#[cfg(feature = "openapi")]
impl utoipa::PartialSchema for UserId {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        let id = utoipa::openapi::schema::ObjectBuilder::new();
        let id = id.schema_type(utoipa::openapi::schema::Type::String);
        id.description(Some("The ID of a person.")).into()
    }
}
#[cfg(feature = "openapi")]
impl utoipa::ToSchema for UserId {}

define_ordered_id! {
    /// The ID of a project.
    ProjectId
}

define_ordered_id! {
    /// The ID of a group of people.
    GroupId
}

define_ordered_id! {
    /// The ID of a role.
    RoleId
}

define_ordered_id! {
    /// The ID of one row of *Who has which role*.
    AssignmentId
}

define_ordered_id! {
    /// The ID of an issue (the internal one; the readable issue ID comes in M3, ADR-0021).
    IssueId
}

define_ordered_id! {
    /// The ID of an issue type (ISS-02).
    IssueTypeId
}

define_ordered_id! {
    /// The ID of an own field (CF-01).
    FieldId
}

define_ordered_id! {
    /// The ID of a release of a project (ISS-08, ADR-0049).
    ReleaseId
}

define_ordered_id! {
    /// The ID of a choice of a *Pick one* or *Pick several* field (CF-04).
    ChoiceId
}

define_ordered_id! {
    /// The ID of a kind of relation (ISS-04).
    RelationKindId
}

define_ordered_id! {
    /// The ID of a relation between two issues (ISS-04).
    RelationId
}

define_ordered_id! {
    /// The ID of a layout of the issue page or the new-issue form (CFG-01).
    LayoutId
}

define_ordered_id! {
    /// The ID of a workflow (WF-01).
    WorkflowId
}

define_ordered_id! {
    /// The ID of a saved search (QRY-06); the address `/s/<id>` carries it.
    SavedSearchId
}

define_ordered_id! {
    /// The ID of a dashboard (CFG-03); the address `/d/<id>` carries it.
    DashboardId
}

define_random_id! {
    /// The ID of a box of a dashboard (CFG-03). Fully random: nothing orders by it, and it tells
    /// nothing of when the box was added or of the other boxes.
    DashboardBoxId
}

define_ordered_id! {
    /// The ID of an e-mailed search (QRY-07).
    SearchMailId
}

define_ordered_id! {
    /// The ID of an own theme; the address of its style sheet `/themes/<id>.css` carries it (THM-04).
    ThemeId
}

define_ordered_id! {
    /// The ID of a request for agents (ADR-0029, amendment M9).
    AgentRequestId
}

define_ordered_id! {
    /// The ID of a file of *Download my data*; the file in `exports/` is named by it (PRIV-03).
    DataExportId
}

define_ordered_id! {
    /// The ID of a comment (ISS-05).
    CommentId
}

define_ordered_id! {
    /// The ID of a time entry (TIME-01, TIME-02).
    TimeEntryId
}

define_ordered_id! {
    /// The ID of one call of an AI tool (AI-21).
    ToolCallId
}

define_ordered_id! {
    /// The ID of a work day of a person (TIME-08, ADR-0035, decision 5).
    WorkDayId
}

define_ordered_id! {
    /// The ID of an away time of a person (PLAN-11, ADR-0030, decision 2).
    AwayTimeId
}

define_ordered_id! {
    /// The ID of a file added to an issue or a comment (ATT-01).
    AttachmentId
}

define_ordered_id! {
    /// The ID of an upload, a file on its way (ATT-01).
    UploadId
}

define_ordered_id! {
    /// The ID of a folder of a project's documents (DOC-01, ADR-0051).
    FolderId
}

define_ordered_id! {
    /// The ID of a document of a project, a page or a file (DOC-01, ADR-0051).
    DocumentId
}

define_ordered_id! {
    /// The ID of a version of a document (DOC-02, ADR-0051).
    DocumentVersionId
}

define_ordered_id! {
    /// The ID of a ready-made page of the organization (DOC-06, ADR-0051).
    ReadyMadePageId
}

define_ordered_id! {
    /// The ID of a tag (TAG-01).
    TagId
}

define_ordered_id! {
    /// The ID of a label of the organization's list (TAG-02).
    LabelId
}

define_ordered_id! {
    /// The ID of a group of labels (TAG-02).
    LabelGroupId
}

define_ordered_id! {
    /// The ID of a run: a change to many issues, a session of an AI app or an attempt of an agent
    /// (ISS-09, AI-38).
    RunId
}

define_ordered_id! {
    /// The ID of a domain event (ADR-0007).
    EventId
}

define_ordered_id! {
    /// The ID of a background job (ADR-0017).
    JobId
}

define_ordered_id! {
    /// The ID of a notification for one person (NTF-01).
    NotificationId
}

define_ordered_id! {
    /// The ID of the record of one backup made or restored (OPS-07).
    BackupId
}

define_random_id! {
    /// The ID of a sign-in session as people see it in *Where you're signed in*. It is not the
    /// secret in the cookie and opens nothing.
    SessionId
}

define_random_id! {
    /// The ID of a passkey a person registered.
    PasskeyId
}

define_random_id! {
    /// The ID of an invitation.
    InvitationId
}

define_random_id! {
    /// The ID of an access key (the part of the key people see in their list). It is not the
    /// secret of the key and opens nothing.
    AccessKeyId
}

define_random_id! {
    /// The ID of an agent: an account that is not a person (AI-30, ADR-0029). It opens nothing.
    AgentId
}

define_random_id! {
    /// The ID an AI app is known by after it registered itself (`client_id`, AI-22, ADR-0042). It is
    /// public and opens nothing.
    OAuthClientId
}

define_random_id! {
    /// The ID of what a person allowed an AI app: one grant (AI-22, ADR-0042). What the list of
    /// *Connected apps* shows and what taking back names. It is not a token and opens nothing.
    GrantId
}

define_random_id! {
    /// The ID of a hand-over of issues to an agent (AI-31). It opens nothing.
    HandOverId
}

define_random_id! {
    /// The ID of a standing rule of an agent (AI-32). It opens nothing.
    StandingRuleId
}

define_random_id! {
    /// The ID of the agent work on one issue (AI-33). It opens nothing.
    AgentWorkId
}

define_random_id! {
    /// The ID of one attempt of an agent (AI-33). It opens nothing.
    AttemptId
}

define_random_id! {
    /// The ID of a question of an agent, or of a proposal of a standing rule (AI-34, AI-32). It
    /// opens nothing.
    AgentNoteId
}

define_random_id! {
    /// The ID of one open editor, made by the browser when a person starts to edit a long text
    /// (ADR-0019). Two tabs of one person are two editors. It opens nothing.
    EditorId
}

define_random_id! {
    /// The token of an edit lock: whoever holds it is the editor that took the lock. A save
    /// without it is refused (ADR-0019). It is not a credential: the session of the request still
    /// decides who the person is.
    LockToken
}

// Random references to records; they say nothing about a person by themselves.
impl crate::personal::NotPersonal for SessionId {}
impl crate::personal::NotPersonal for EditorId {}
impl crate::personal::NotPersonal for LockToken {}
impl crate::personal::NotPersonal for PasskeyId {}
impl crate::personal::NotPersonal for InvitationId {}
impl crate::personal::NotPersonal for AccessKeyId {}
impl crate::personal::NotPersonal for AgentId {}
impl crate::personal::NotPersonal for OAuthClientId {}
impl crate::personal::NotPersonal for GrantId {}
impl crate::personal::NotPersonal for DashboardBoxId {}
impl crate::personal::NotPersonal for HandOverId {}
impl crate::personal::NotPersonal for StandingRuleId {}
impl crate::personal::NotPersonal for AgentWorkId {}
impl crate::personal::NotPersonal for AttemptId {}
impl crate::personal::NotPersonal for AgentNoteId {}

/// The ID of a record whose kind is named next to it, for example in an event (ADR-0007). It can
/// hold the ID of any kind of record, so it takes any UUID version.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(Uuid);

id_common!(EntityId, ANY_VERSION);

// A generic record ID may point to a person's record. It counts as not personal here because the
// person is protected by the marks on what names them (the actor and changes of an event); see
// "Limits of the marks" in docs/privacy/personal-data.md.
impl crate::personal::NotPersonal for EntityId {}

/// Every kind of ID can stand for "some record", next to the name of its kind. The conversion
/// keeps the bytes.
macro_rules! into_entity_id {
    ($($name:ident),+) => {
        $(impl From<$name> for EntityId {
            fn from(id: $name) -> Self {
                Self(id.0)
            }
        })+
    };
}

into_entity_id!(
    UserId,
    ProjectId,
    GroupId,
    RoleId,
    AssignmentId,
    IssueId,
    IssueTypeId,
    ReleaseId,
    FieldId,
    ChoiceId,
    RelationKindId,
    RelationId,
    LayoutId,
    WorkflowId,
    SavedSearchId,
    DashboardId,
    DashboardBoxId,
    SearchMailId,
    ThemeId,
    AgentRequestId,
    DataExportId,
    CommentId,
    TimeEntryId,
    WorkDayId,
    AwayTimeId,
    ToolCallId,
    AttachmentId,
    UploadId,
    FolderId,
    DocumentId,
    DocumentVersionId,
    ReadyMadePageId,
    TagId,
    LabelId,
    LabelGroupId,
    RunId,
    EventId,
    JobId,
    NotificationId,
    SessionId,
    PasskeyId,
    InvitationId,
    AccessKeyId,
    AgentId,
    OAuthClientId,
    GrantId,
    HandOverId,
    StandingRuleId,
    AgentWorkId,
    AttemptId,
    AgentNoteId,
    BackupId
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordered_ids_are_version_7_and_sort_by_time() {
        let mut source = SequentialIds::default();
        let first = IssueId::generate(&mut source).unwrap();
        let second = IssueId::generate(&mut source).unwrap();
        assert_eq!(first.0.get_version_num(), 7);
        assert!(first < second);
        assert!(first.created_at_millis() < second.created_at_millis());
        assert_eq!(first.created_at_millis(), 1_767_225_600_001);
    }

    #[test]
    fn from_parts_puts_the_time_into_the_id() {
        let time: Timestamp = "2026-10-04T08:30:00Z".parse().unwrap();
        let id = ProjectId::from_parts(time, [7; 10]).unwrap();
        assert_eq!(
            i64::try_from(id.created_at_millis()).unwrap(),
            time.as_millisecond()
        );
        assert_eq!(ProjectId::from_parts(time, [7; 10]), Ok(id));
        let before_1970: Timestamp = "1969-12-31T23:59:59Z".parse().unwrap();
        assert_eq!(
            ProjectId::from_parts(before_1970, [0; 10]),
            Err(IdError::BadTime)
        );
    }

    #[test]
    fn person_ids_are_random_version_4() {
        let mut source = SequentialIds::default();
        let first = UserId::generate(&mut source);
        let second = UserId::generate(&mut source);
        assert_eq!(first.0.get_version_num(), 4);
        assert_ne!(first, second);
        assert!(first.to_string().parse::<UserId>().is_ok());
        // A time-ordered ID is not a person ID, and the other way round.
        assert_eq!(
            first.to_string().parse::<ProjectId>(),
            Err(IdError::WrongVersion)
        );
    }

    #[test]
    fn auth_08_the_account_of_an_agent_is_told_from_every_person() {
        let mut source = SequentialIds::default();
        let agent = AgentId::generate(&mut source);
        let account = UserId::of_agent(agent);
        assert_eq!(account.agent(), Some(agent));
        assert_eq!(account.person(), None);
        // It is stored and read like the ID of a person, and is none.
        assert_eq!(UserId::from_bytes(account.to_bytes()), Ok(account));
        assert_eq!(account.to_string().parse::<UserId>(), Ok(account));
        assert_ne!(account, UserId::from_random(agent.to_bytes()));
        let person = UserId::generate(&mut source);
        assert_eq!(person.agent(), None);
        assert_eq!(person.person(), Some(person));
        // No other kind of ID takes it.
        assert_eq!(
            AgentId::from_bytes(account.to_bytes()),
            Err(IdError::WrongVersion)
        );
    }

    #[test]
    fn display_and_parse_round_trip() {
        let id = EventId::generate(&mut SequentialIds::default()).unwrap();
        let text = id.to_string();
        assert_eq!(text.len(), 36);
        assert_eq!(text.parse::<EventId>(), Ok(id));
        assert_eq!(EventId::from_bytes(id.to_bytes()), Ok(id));
    }

    #[test]
    fn only_the_plain_form_of_the_right_uuid_version_is_accepted() {
        let good = "0190f4c2-7a3e-7c1d-9b52-3d6e8f1a2b4c";
        assert!(good.parse::<ProjectId>().is_ok());
        assert!(good.to_uppercase().parse::<ProjectId>().is_ok());
        for text in [
            "",
            "0190f4c27a3e7c1d9b523d6e8f1a2b4c",
            "{0190f4c2-7a3e-7c1d-9b52-3d6e8f1a2b4c}",
            "urn:uuid:0190f4c2-7a3e-7c1d-9b52-3d6e8f1a2b4c",
            "WEB-142",
        ] {
            assert_eq!(text.parse::<ProjectId>(), Err(IdError::NotAnId), "{text}");
        }
        assert_eq!(
            "550e8400-e29b-41d4-a716-446655440000".parse::<ProjectId>(),
            Err(IdError::WrongVersion)
        );
    }

    #[test]
    fn serde_uses_the_text_form() {
        let id = EventId::generate(&mut SequentialIds::default()).unwrap();
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, format!("\"{id}\""));
        assert_eq!(serde_json::from_str::<EventId>(&json).unwrap(), id);
        assert!(serde_json::from_str::<EventId>("\"nope\"").is_err());
        assert!(serde_json::from_str::<EventId>("7").is_err());
    }

    #[test]
    fn a_generic_entity_id_takes_every_kind_of_id() {
        let person = UserId::generate(&mut SequentialIds::default());
        let entity = EntityId::from(person);
        assert_eq!(entity.to_string(), person.to_string());
        assert_eq!(entity.to_string().parse::<EntityId>(), Ok(entity));
    }

    #[test]
    fn debug_names_the_kind_and_not_the_wrapper() {
        let id = UserId::generate(&mut SequentialIds::default());
        assert_eq!(format!("{id:?}"), format!("UserId({id})"));
    }
}
