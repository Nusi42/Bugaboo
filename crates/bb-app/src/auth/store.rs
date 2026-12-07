//! The port of the sign-in use cases: what they need from storage.
//!
//! Reads take `&self`. **Writes** take the open transaction and are called from inside
//! `record_change` of [`ChangeStore`], so a change and its domain event are committed together
//! (ARCH-EVENTS). A few technical writes are not domain changes and have their own methods: the
//! time a session was last used, the encrypted secret of the code app, and the security log.

use std::fmt;
use std::future::Future;

use bb_core::access_key::AccessKey;
use bb_core::event::EntityRef;
use bb_core::id::{AccessKeyId, InvitationId, PasskeyId, ProjectId, RoleId, SessionId, UserId};
use bb_core::network::NetworkPrefix;
use bb_core::person::{KnownPerson, Person};
use bb_core::security_log::Digest;
use bb_core::settings::SettingValue;
use bb_core::sign_in::{
    Invitation, SecurityAction, SetupCode, SignInSession, StoredPasskey, TotpStep, TwoStep,
};
use bb_core::version::Version;
use bb_policy::Permission;
use jiff::Timestamp;
use zeroize::Zeroizing;

use super::sign_up::SignUpStore;
use super::types::ProjectChoice;
use crate::access::PolicyStore;
use crate::ai::AiStore;
use crate::ai::NeverSentStore;
use crate::ai::tools::ToolCallStore;
use crate::comments::CommentStore;
use crate::editing::EditStore;
use crate::fields::FieldStore;
use crate::files::AttachmentStore;
use crate::follow::FollowStore;
use crate::history::HistoryStore;
use crate::issues::IssueStore;
use crate::layouts::LayoutStore;
use crate::many_changes::ManyChangeStore;
use crate::notifications::{HandleStore, NotificationStore};
use crate::offers::OfferStore;
use crate::pins::PinStore;
use crate::ports::ChangeStore;
use crate::projects::ProjectStore;
use crate::recently_opened::OpenedStore;
use crate::relations::RelationStore;
use crate::saved_searches::SavedSearchStore;
use crate::search::SearchStore;
use crate::settings::SettingsStore;
use crate::store_macros::{queries, reads, writes};
use crate::tags::TagStore;
use crate::text_index::TextIndexStore;
use crate::time::TimeStore;
use crate::work_times::WorkTimesStore;
use crate::workflows::WorkflowStore;
use crate::working_hours::WorkingHoursStore;

/// A person with the password hash they sign in with.
#[derive(Clone)]
pub struct Account {
    /// The person.
    pub person: Person,
    /// The stored password hash.
    pub password_hash: Option<String>,
}

/// A session with the person it belongs to.
#[derive(Clone)]
pub struct SessionRecord {
    /// The session.
    pub session: SignInSession,
    /// The person.
    pub person: Person,
}

// A password hash, a session hash and an e-mail address never show in a log or a failed test:
// `Debug` writes only who it is.
impl fmt::Debug for Account {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Account")
            .field("person", &self.person.id)
            .field("has_password", &self.password_hash.is_some())
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for SessionRecord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SessionRecord")
            .field("session", &self.session.id)
            .field("person", &self.person.id)
            .finish_non_exhaustive()
    }
}

/// An access key with what it may do and where, as stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessKeyRecord {
    /// The key (never its secret: only the hash is stored).
    pub key: AccessKey,
    /// The single permissions, for a key whose choice is *More options*; empty otherwise.
    pub permissions: Vec<Permission>,
    /// The projects the key is limited to; empty for every project of its owner.
    pub projects: Vec<ProjectId>,
}

/// What a search of people looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchIn {
    /// The names.
    Names,
    /// The names and the e-mail addresses.
    NamesAndAddresses,
    /// The start of the names: those that begin with the whole text, without regard to capitals.
    NameStarts,
}

/// Which people a page of people holds (ADR-0044, decisions 5 and 6). A removed person is in no
/// page: what is left of them is a tombstone with no name to find.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeopleOf {
    /// The active people: what a pick of people offers. A switched-off person is offered nowhere.
    Active,
    /// The active and the switched-off people: the list of *Manage people*, where a switched-off
    /// person is switched on again, and the names a search reads, which still find the issues of a
    /// switched-off person.
    NotRemoved,
}

/// Where a page of people ends: the name of the last one (as it is written) and their ID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeoplePosition {
    /// The name of the last person of the page.
    pub name: String,
    /// Their ID.
    pub id: UserId,
}

/// The settings that sign-in depends on, as the registry resolves them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthSettings {
    /// Minutes without activity before a session ends.
    pub session_idle_minutes: i64,
    /// Hours a session lasts at most.
    pub session_absolute_hours: i64,
    /// Whether people may sign up on their own.
    pub sign_up_enabled: bool,
    /// The approved e-mail domains, separated by commas.
    pub sign_up_domains: String,
    /// Days a new access key lives when the person picks no other date.
    pub access_key_default_days: i64,
    /// The most days an access key can live.
    pub access_key_longest_days: i64,
}

/// Something to write into the security log.
#[derive(Clone, Debug)]
pub struct SecurityEvent {
    /// When it happened.
    pub time: Timestamp,
    /// Who did it, if known.
    pub person: Option<UserId>,
    /// What happened.
    pub action: SecurityAction,
    /// The record it was about, if one.
    pub subject: Option<EntityRef>,
    /// Where it came from, shortened.
    pub network: Option<NetworkPrefix>,
}

/// People, their accounts and their passwords. What the sign-in use cases need from storage for them.
pub trait AccountStore: ChangeStore + 'static {
    reads! {
        /// The person with this (lower-case) address and their password hash.
        fn account_by_email(email: &str) -> Option<Account>;
        /// The person with this ID.
        fn person(id: UserId) -> Option<Person>;
        /// The people with these IDs and their standing, in one read; an ID of nobody is left
        /// out.
        fn people_of(ids: &[UserId]) -> Vec<KnownPerson>;
        /// People of `whom` by name (without regard to capitals, then by ID), with their standing,
        /// after the position `after` (the last one of the page before), at most `limit`. With
        /// `search`, only those whose name holds the words, or, when it looks at the names and the
        /// addresses, whose address does too.
        fn people_page(
            search: Option<&str>,
            look_at: SearchIn,
            whom: PeopleOf,
            after: Option<&PeoplePosition>,
            limit: u64
        ) -> Vec<KnownPerson>;
        /// People of `whom` whose names have one of these keys (`bb_core::names::name_key`), with
        /// their standing, by name (then by ID), after the position `after`, at most `limit`: what
        /// the names of a search stand for, one name or many at once.
        fn people_named(
            keys: &[String],
            whom: PeopleOf,
            after: Option<&PeoplePosition>,
            limit: u64
        ) -> Vec<KnownPerson>;
    }

    writes! {
        /// Adds a person with their password hash.
        fn insert_person(person: &Person, password_hash: &str, at: Timestamp) -> ();
        /// Replaces the password hash of a person.
        fn set_password(person: UserId, password_hash: &str, at: Timestamp) -> ();
        /// Clears the name of a removed person and replaces their e-mail address with `address`
        /// (`bb_core::person::cleared_address`), ADR-0044, decision 6.
        fn clear_person(person: UserId, address: &str) -> ();
    }
}

/// Sign-in sessions. What the sign-in use cases need from storage for them.
pub trait SessionStore: ChangeStore + 'static {
    reads! {
        /// The session with this secret hash and its person; none when the person is not active
        /// (switched off or removed), so their session opens nothing from the next request on.
        fn session_by_hash(hash: &Digest) -> Option<SessionRecord>;
        /// The sessions of a person, newest first.
        fn sessions_of(person: UserId) -> Vec<SignInSession>;
        /// Records when a session was last used. Bookkeeping, not a domain change.
        fn touch_session(id: SessionId, at: Timestamp) -> ();
    }

    writes! {
        /// Adds a session.
        fn insert_session(session: &SignInSession) -> ();
        /// Removes a session; `false` if there was none.
        fn delete_session(id: SessionId) -> bool;
        /// Removes all sessions of a person, except one if given. Returns how many went.
        fn delete_sessions_of(person: UserId, except: Option<SessionId>) -> u64;
        /// Removes at most `limit` of the sessions nobody can use any more: active ones idle since
        /// before `idle_before` or started before `absolute_before`, and pending ones started
        /// before `pending_before`. One step of the purge; returns how many went.
        fn purge_sessions(
            idle_before: Timestamp,
            absolute_before: Timestamp,
            pending_before: Timestamp,
            limit: u64
        ) -> u64;
        /// Forgets the shortened network address of at most `limit` of the sessions started before
        /// `before` (the keep period of IP addresses, ADR-0045). One step; returns how many.
        fn forget_old_networks(before: Timestamp, limit: u64) -> u64;
    }
}

/// The second step: the code app, backup codes and passkeys. What the sign-in use cases need from storage for them.
pub trait SecondStepStore: ChangeStore + 'static {
    reads! {
        /// How the code app of a person is set up.
        fn two_step(person: UserId) -> Option<TwoStep>;
        /// The shared secret of the code app of a person.
        fn totp_secret(person: UserId) -> Option<Zeroizing<Vec<u8>>>;
        /// How many backup codes of a person are unused.
        fn backup_codes_left(person: UserId) -> i64;
        /// The passkeys of a person, oldest first.
        fn passkeys_of(person: UserId) -> Vec<StoredPasskey>;
        /// Whether the person needs a second step: the organization asks it of everybody, or any
        /// role they hold anywhere (their own rows and their groups', at any place) has the
        /// switch for two-step sign-in (ADR-0025, decision 7).
        fn second_step_required(person: UserId) -> bool;
        /// Whether the person has a second step they can sign in with: a confirmed code app or
        /// a passkey.
        fn has_second_step(person: UserId) -> bool;
        /// The people with the role, their own rows and their groups' at any place, who have no
        /// second step yet.
        fn people_without_second_step(role: RoleId) -> Vec<UserId>;
        /// Stores the shared secret of the code app of a person, encrypted. Replaces an older one.
        fn put_totp_secret(person: UserId, secret: &[u8], at: Timestamp) -> ();
        /// Deletes the shared secret of the code app of a person.
        fn delete_totp_secret(person: UserId) -> ();
    }

    writes! {
        /// Adds or replaces the code app record of a person.
        fn upsert_two_step(step: &TwoStep) -> ();
        /// Marks the code app of a person as confirmed.
        fn confirm_two_step(person: UserId) -> ();
        /// Removes the code app record and the backup codes of a person.
        fn delete_two_step(person: UserId) -> ();
        /// Remembers that a code for `step` was used, if that is newer than the newest step used
        /// before. `false` means the code was used already (or the code app is not set up).
        fn accept_totp_step(person: UserId, step: TotpStep) -> bool;
        /// Replaces the backup codes of a person with new ones.
        fn replace_backup_codes(person: UserId, hashes: &[Digest]) -> ();
        /// Uses up a backup code; `false` if there is no such unused code.
        fn use_backup_code(person: UserId, hash: &Digest, at: Timestamp) -> bool;
        /// Adds a passkey.
        fn insert_passkey(passkey: &StoredPasskey) -> ();
        /// Records a sign-in with a passkey and, if given, its new counter.
        fn use_passkey(id: PasskeyId, data: Option<&str>, at: Timestamp) -> ();
        /// Removes a passkey of a person; `false` if there was none.
        fn delete_passkey(person: UserId, id: PasskeyId) -> bool;
    }
}

/// Invitations and the setup code of the first start. What the sign-in use cases need from storage for them.
pub trait InvitationStore: ChangeStore + 'static {
    reads! {
        /// The setup code of the first start, if one is waiting.
        fn setup_code() -> Option<SetupCode>;
        /// The invitation with this secret hash.
        fn invitation_by_hash(hash: &Digest) -> Option<Invitation>;
        /// The invitations that have not been used and have not run out, newest first (then by
        /// ID), after the position `after` (the last one of the page before), at most `limit`.
        fn open_invitations(
            now: Timestamp,
            after: Option<(Timestamp, InvitationId)>,
            limit: u64
        ) -> Vec<Invitation>;
    }

    writes! {
        /// Adds an invitation.
        fn insert_invitation(invitation: &Invitation) -> ();
        /// Removes an invitation; `false` if there was none.
        fn delete_invitation(id: InvitationId) -> bool;
        /// Takes back the invitations `person` made that were not used yet (*Switch off*); how
        /// many.
        fn delete_open_invitations_by(person: UserId) -> u64;
        /// Uses up an invitation if it is unused and has not run out; `false` otherwise.
        fn use_invitation(id: InvitationId, now: Timestamp) -> bool;
        /// Stores the hash of the setup code, replacing an older one.
        fn put_setup_code(code: &SetupCode) -> ();
        /// Removes the setup code with this hash; `false` if there is none (somebody else used it
        /// first, or the hash is another one).
        fn take_setup_code(hash: &Digest) -> bool;
        /// Removes the setup code, whatever it is (setup is over).
        fn clear_setup_code() -> ();
    }
}

/// Access keys, and the projects a person may choose for one. What the sign-in use cases need from storage for them.
pub trait AccessKeyStore: ChangeStore + 'static {
    queries! {
        /// The access key with this ID, without what it may do and where.
        fn access_key(id: AccessKeyId) -> Option<AccessKey> = access_key_in;
    }

    reads! {
        /// The access key with this secret hash, with what it may do and where.
        fn access_key_by_hash(hash: &Digest) -> Option<AccessKeyRecord>;
        /// The access keys of a person, newest first (then by ID), after the position `after`
        /// (the last one of the page before), at most `limit`.
        fn access_keys_of(
            owner: UserId,
            after: Option<(Timestamp, AccessKeyId)>,
            limit: u64
        ) -> Vec<AccessKeyRecord>;
        /// How many access keys a person has.
        fn access_key_count(owner: UserId) -> i64;
        /// The projects by short name after `after` (a short name, or the start), leaving out the
        /// first `skip` of them, at most `limit`: what a person chooses from for an access key.
        fn projects_after(after: Option<&str>, skip: u64, limit: u64) -> Vec<ProjectChoice>;
        /// Records when an access key was used, to the minute. Bookkeeping, not a domain change.
        fn touch_access_key(id: AccessKeyId, at: Timestamp) -> ();
    }

    writes! {
        /// Adds an access key with its permissions and projects.
        fn insert_access_key(record: &AccessKeyRecord) -> ();
        /// Removes an access key of its owner; `false` if the owner has no such key.
        fn delete_access_key(owner: UserId, id: AccessKeyId) -> bool;
        /// Removes every access key of a person and returns their IDs.
        fn delete_access_keys_of(owner: UserId) -> Vec<AccessKeyId>;
    }
}

/// What the sign-in use cases need from storage: every part of it, and the errors of a change.
pub trait AuthStore:
    AccountStore
    + SessionStore
    + SecondStepStore
    + InvitationStore
    + AccessKeyStore
    + super::oauth_store::OAuthStore
    + crate::agents::AgentStore
    + crate::agent_work::AgentWorkRecords
    + EditStore
    + PolicyStore
    + ProjectStore
    + IssueStore
    + RelationStore
    + crate::releases::ReleaseStore
    + TagStore
    + ManyChangeStore
    + crate::runs::RunRecordStore
    + CommentStore
    + AttachmentStore
    + crate::documents::DocumentStore
    + crate::documents::RestrictionStore
    + crate::documents::DocumentLinkStore
    + crate::files::FileCheckStore
    + FollowStore
    + HistoryStore
    + TextIndexStore
    + NotificationStore
    + OfferStore
    + HandleStore
    + SignUpStore
    + FieldStore
    + LayoutStore
    + WorkflowStore
    + SettingsStore
    + SavedSearchStore
    + crate::dashboards::DashboardStore
    + crate::search_mail::SearchMailStore
    + PinStore
    + OpenedStore
    + crate::themes::ThemeStore
    + crate::backups::BackupStore
    + SearchStore
    + TimeStore
    + WorkingHoursStore
    + crate::keeping::OldRecordStore
    + WorkTimesStore
    + crate::plan::TimelineStore
    + AiStore
    + NeverSentStore
    + ToolCallStore
    + crate::privacy::export::ExportStore
    + crate::ports::PersonData
    + crate::people::StandingStore
    + crate::privacy::replay::ReplayStore
    + crate::people::CorrectionStore
    + crate::privacy::removal::RemovalStore
    + crate::agents::AgentRequestStore
    + 'static
{
    /// Whether the error is a unique key that was used twice (for example the e-mail address of
    /// two people at the same moment).
    fn is_duplicate(error: &Self::Error) -> bool;

    /// The error a change returns to stop and undo itself: the check it made inside the
    /// transaction failed (a code was used twice, an invitation was taken first). Nothing it
    /// wrote stays, and no event is appended.
    fn aborted() -> Self::Error;

    /// Whether the error is the one from [`Self::aborted`].
    fn is_aborted(error: &Self::Error) -> bool;

    /// Whether the error says that other writers kept changing the same row, so the change may be
    /// tried again from the start (it was undone).
    fn is_contended(error: &Self::Error) -> bool;

    /// Whether the error says that the database stayed busy with its own upkeep past the last try
    /// of a write (ADR-0017): nothing was written, and the person may try again a little later.
    fn is_busy(error: &Self::Error) -> bool;

    /// The error a change returns when a rule of the policy engine stops it (the last
    /// administrator, no escalation): nothing it wrote stays, and no event is appended.
    fn refused(refusal: bb_policy::guards::Refusal) -> Self::Error;

    /// The rule behind an error made by [`Self::refused`].
    fn as_refusal(error: &Self::Error) -> Option<bb_policy::guards::Refusal>;

    /// The text of an error, for the log.
    fn describe(error: &Self::Error) -> String;

    reads! {
        /// The sign-in settings.
        fn auth_settings() -> AuthSettings;
        /// The version of the sign-up policy: `0` until it is changed the first time.
        fn sign_up_policy_version() -> i64;
        /// Adds an entry to the security log.
        fn append_security_log(event: &SecurityEvent) -> ();
        /// Deletes the oldest whole blocks of the security log whose entries are all older than
        /// `before`, as many as fit in `limit` entries but at least one, and signs the checkpoint
        /// they leave (M1-F21): one step of the purge. Returns how many entries went.
        fn prune_security_log(before: Timestamp, now: Timestamp, limit: u64) -> u64;
        /// Makes the statistics the database chooses its indexes by again, from every row, for each
        /// table that is out of date. Returns whether it analysed a table.
        fn refresh_statistics() -> bool;
    }

    writes! {
        /// Counts the version of the sign-up policy up, after its two values were written, and
        /// says whether it was still at `version`.
        fn count_sign_up_policy_up(version: Version) -> bool;
        /// Stores the value of a setting of the whole organization.
        fn put_setting(key: &str, value: &SettingValue, at: Timestamp) -> ();
        /// Adds an entry to the security log as part of the change: it is committed with what the
        /// change wrote, or not at all, so a change is never committed without its entry.
        fn append_security_log_in_change(event: &SecurityEvent) -> ();
    }
}

#[cfg(test)]
mod tests {
    use bb_core::id::{SessionId, UserId};
    use bb_core::network::NetworkPrefix;
    use bb_core::sign_in::SessionStage;

    use super::*;

    #[test]
    fn sec_16_debug_output_of_an_account_and_a_session_hides_hashes_and_addresses() {
        let person = Person {
            id: UserId::from_random([3; 16]),
            display_name: "Ada Lovelace".to_owned(),
            email: "ada@example.test".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
        };
        let account = Account {
            person: person.clone(),
            password_hash: Some("$argon2id$PASSWORD-HASH".to_owned()),
        };
        let record = SessionRecord {
            session: SignInSession {
                id: SessionId::from_random([4; 16]),
                person: person.id,
                token_hash: Digest::new([0xAB; 32]),
                stage: SessionStage::Active,
                created_at: Timestamp::UNIX_EPOCH,
                last_seen_at: Timestamp::UNIX_EPOCH,
                network: NetworkPrefix::from_stored("203.0.113.0"),
                device: "Firefox|Windows".to_owned(),
            },
            person: person.clone(),
        };
        let shown = format!("{account:?} {record:?}");
        for secret in [
            "PASSWORD-HASH",
            "argon2",
            "ada@example.test",
            "Ada Lovelace",
            "abababab",
            "203.0.113",
        ] {
            assert!(!shown.contains(secret), "{secret} shows in {shown}");
        }
        assert!(shown.contains(&person.id.to_string()));
    }
}
