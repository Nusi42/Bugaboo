//! An in-memory store for the tests of the use cases (M1-F18, M1-F52): the same ports as the
//! database adapter, kept in plain lists, with the two failures that tests need to cause — a
//! security log that cannot be written and a store that fails when a change is committed.
//!
//! A change runs on a copy of the state and replaces the state only when it succeeded, together
//! with its domain event, as the database does with a transaction; a change that stops itself or
//! fails leaves nothing behind.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use bb_core::access::{Assignment, Group, GroupMember};
use bb_core::comment::{Comment, CommentVersion, Mention};
use bb_core::edit::{Draft, EditLock, EditNotice};
use bb_core::event::DomainEvent;
use bb_core::follow::Follower;
use bb_core::history::HistoryEntry;
use bb_core::id::{ProjectId, UserId};
use bb_core::issue::{AssignedPerson, Issue, IssueAlias, IssueType};
use bb_core::person::Person;
use bb_core::project::{Project, ProjectAlias};
use bb_core::relation::{IssueParent, Relation, RelationKind};
use bb_core::security_log::Digest;
use bb_core::sign_in::{Invitation, SetupCode, SignInSession, StoredPasskey, TwoStep};
use bb_policy::LevelRules;
use bb_policy::guards::Refusal;
use jiff::Timestamp;

use crate::access::RoleRecord;
use crate::auth::{AccessKeyRecord, SecurityEvent};
use crate::hashed_key::HashedKey;
use crate::ports::{BoxFuture, ChangeStore};

thread_local! {
    /// Whether the next key to be stored finds its public prefix taken (once). Tests run on a
    /// thread each, so one test cannot set it for another.
    pub(super) static CLASH_ONCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Removes at most `limit` of the rows that are `old`, the first ones in the list, as one step of a
/// purge of the database does (`KEEP_STEP_ROWS`); returns how many went.
pub(crate) fn remove_at_most<T>(rows: &mut Vec<T>, limit: u64, old: impl Fn(&T) -> bool) -> u64 {
    let mut removed = 0;
    rows.retain(|row| {
        if removed < limit && old(row) {
            removed += 1;
            false
        } else {
            true
        }
    });
    removed
}

/// The next access key that is stored is refused once, as if its public prefix were taken.
pub(crate) fn clash_the_next_key_prefix() {
    CLASH_ONCE.set(true);
}

/// What the fake store can fail with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FakeError {
    /// A change stopped itself (a check inside it failed).
    Aborted,
    /// A key was used twice.
    Duplicate,
    /// A rule of the policy engine stopped a change.
    Refused(Refusal),
    /// Other writers kept changing the same row (the test made it, see `contended_replaces`).
    Contended,
    /// The database stayed busy with its upkeep past the last try of a write (the test made it).
    Busy,
    /// The store itself failed (the test made it).
    Failed,
}

impl fmt::Display for FakeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{self:?}")
    }
}

/// Everything the store holds. Cloned for a change and put back when the change succeeded.
#[derive(Clone, Default)]
pub(crate) struct State {
    /// A switch of the tests: how many more times counting the version of a hand-over up finds it
    /// changed, as if another piece of it closed at the same moment. A count shared by every copy
    /// of the state, so a change that is rolled back still uses a try up.
    pub(crate) touches_fail: Arc<std::sync::atomic::AtomicU32>,
    /// What the reads of the trash asked for, in rows each: a count shared by every copy of the state, so the tests see
    /// how far a read of the trash reaches into the database.
    pub(crate) trash_reads: Arc<Mutex<Vec<u64>>>,
    /// A switch of the tests: a hand-over cannot be ended, as if it changed at every try.
    pub(crate) hand_overs_cannot_end: bool,
    /// A switch of the tests: every look for what came after a run finds one more change that no
    /// look found before, as if somebody went on changing the issues (an undo that is always told
    /// the run changed meanwhile).
    pub(crate) later_changes_keep_coming: bool,
    pub(crate) people: Vec<(Person, Option<String>)>,
    /// The standings of the people who are not active (PRIV-04).
    pub(crate) standings: Vec<bb_core::person::PersonStanding>,
    /// The lines of the replay list that wait for its file (ADR-0044, decision 8).
    pub(crate) replay_waiting: Vec<String>,
    /// What each removal asked the changes to be scrubbed of, with its person (PRIV-04): the
    /// in-memory store keeps its events outside the state, so a test reads the request.
    pub(crate) scrubs: Vec<(UserId, crate::privacy::removal::Scrub)>,
    /// The steps of the scrub of words a removal's job ran, each with the place it began at.
    pub(crate) word_scrubs: Vec<(
        crate::privacy::removal::Scrub,
        crate::privacy::removal::ScrubPlace,
    )>,
    pub(crate) sessions: Vec<SignInSession>,
    pub(crate) two_steps: Vec<TwoStep>,
    pub(crate) totp_secrets: Vec<(UserId, Vec<u8>)>,
    pub(crate) backup_codes: Vec<(UserId, Digest, Option<Timestamp>)>,
    pub(crate) passkeys: Vec<StoredPasskey>,
    pub(crate) invitations: Vec<Invitation>,
    pub(crate) access_keys: Vec<AccessKeyRecord>,
    pub(crate) setup_code: Option<SetupCode>,
    pub(crate) settings: Vec<super::fake_settings::FakeSetting>,
    /// The counter of the versions of each person's own settings: it never goes back.
    pub(crate) person_counters: std::collections::BTreeMap<UserId, i64>,
    pub(crate) starting_roles_made: bool,
    pub(crate) legacy_administrators: Vec<UserId>,
    pub(crate) roles: Vec<RoleRecord>,
    pub(crate) rules: LevelRules,
    pub(crate) groups: Vec<Group>,
    pub(crate) members: Vec<GroupMember>,
    pub(crate) assignments: Vec<Assignment>,
    pub(crate) projects: Vec<Project>,
    pub(crate) aliases: Vec<ProjectAlias>,
    pub(crate) sign_up_version: i64,
    pub(crate) locks: Vec<EditLock>,
    /// How many times replacing a lock still fails as contended (a test sets it). It is shared
    /// between the copies of the state, so a change that fails does not give the count back.
    pub(crate) contended_replaces: Arc<std::sync::atomic::AtomicUsize>,
    pub(crate) drafts: Vec<Draft>,
    pub(crate) notices: Vec<EditNotice>,
    pub(crate) issue_types: Vec<IssueType>,
    pub(crate) issues: Vec<Issue>,
    pub(crate) assigned_people: Vec<AssignedPerson>,
    pub(crate) issue_aliases: Vec<IssueAlias>,
    pub(crate) counters: Vec<(ProjectId, i64)>,
    pub(crate) relation_kinds: Vec<RelationKind>,
    pub(crate) relations: Vec<Relation>,
    pub(crate) parents: Vec<IssueParent>,
    pub(crate) comments: Vec<Comment>,
    pub(crate) stored_files: Vec<bb_core::files::StoredFile>,
    pub(crate) file_checks: Vec<bb_core::file_check::FileCheck>,
    /// The version of the virus check, as its policy row would hold it.
    pub(crate) virus_check_version: i64,
    pub(crate) attachments: Vec<bb_core::files::Attachment>,
    pub(crate) uploads: Vec<bb_core::files::Upload>,
    pub(crate) folders: Vec<bb_core::document::Folder>,
    /// The texts read from stored files for search.
    pub(crate) file_texts: Vec<bb_core::text_index::FileText>,
    pub(crate) documents: Vec<bb_core::document::Document>,
    pub(crate) document_versions: Vec<bb_core::document::DocumentVersion>,
    pub(crate) restrictions: Vec<bb_core::document_restriction::Restriction>,
    pub(crate) document_links: Vec<bb_core::document::links::DocumentIssueLink>,
    pub(crate) document_followers: Vec<bb_core::document::links::DocumentFollower>,
    pub(crate) ready_made_pages: Vec<bb_core::document::ready_made::ReadyMadePage>,
    /// When the ready-made pages the organization starts with were copied in.
    pub(crate) ready_made_pages_made: Option<Timestamp>,
    pub(crate) file_locks: Vec<bb_core::document::FileLock>,
    pub(crate) comment_versions: Vec<CommentVersion>,
    pub(crate) mentions: Vec<Mention>,
    pub(crate) followers: Vec<Follower>,
    pub(crate) pins: Vec<bb_core::pin::Pin>,
    pub(crate) opened: Vec<bb_core::recently_opened::Opened>,
    pub(crate) history: Vec<HistoryEntry>,
    /// How many events the history has finished (their place in the outbox).
    pub(crate) history_position: i64,
    /// How far the consumer of the text index has read (the in-memory store keeps no index).
    pub(crate) text_index_position: i64,
    pub(crate) notifications: Vec<bb_core::notification::Notification>,
    pub(crate) handles: Vec<bb_core::handle::PersonHandle>,
    pub(crate) sign_up_invitations: Vec<bb_core::sign_up_invitation::SignUpInvitation>,
    pub(crate) sign_up_mail: Vec<bb_core::sign_up_invitation::SignUpMail>,
    pub(crate) e_mail_changes: Vec<bb_core::e_mail_change::EmailChange>,
    /// How many events the notifications reader has finished (their place in the outbox).
    pub(crate) notification_position: i64,
    /// The password of the mail server, as the secrets table would hold it (not encrypted here).
    pub(crate) mail_password: Option<Vec<u8>>,
    /// The key of the AI provider, as the secrets table would hold it (not encrypted here).
    pub(crate) ai_key: Option<Vec<u8>>,
    /// The random words of the references of the assistant that were applied, with the moment each
    /// runs out.
    pub(crate) used_references: std::collections::HashMap<String, Timestamp>,
    /// The agreement an administrator confirmed for the AI provider.
    pub(crate) ai_agreement: Option<bb_core::ai::Agreement>,
    pub(crate) field_definitions: Vec<crate::fields::Definition>,
    pub(crate) field_values: Vec<super::fake_fields::FakeValue>,
    pub(crate) tags: Vec<bb_core::tags::Tag>,
    pub(crate) tag_projects: Vec<bb_core::tags::TagProject>,
    pub(crate) issue_tags: Vec<bb_core::tags::IssueTag>,
    pub(crate) label_groups: Vec<bb_core::tags::LabelGroup>,
    pub(crate) labels: Vec<bb_core::tags::Label>,
    pub(crate) issue_labels: Vec<bb_core::tags::IssueLabel>,
    pub(crate) releases: Vec<bb_core::project_release::Release>,
    /// How many times the releases of projects were read, shared by every copy of the state.
    pub(crate) release_list_reads: Arc<std::sync::atomic::AtomicUsize>,
    pub(crate) found_in: Vec<bb_core::project_release::IssueFoundIn>,
    pub(crate) jobs: Vec<bb_core::job::Job>,
    pub(crate) many_changes_runs: Vec<bb_core::many_changes::ManyChangeRun>,
    pub(crate) layouts: Vec<bb_core::layout::StoredLayout>,
    pub(crate) workflows: Vec<bb_core::workflow::StoredWorkflow>,
    pub(crate) workflow_uses: Vec<bb_core::workflow::WorkflowUse>,
    pub(crate) offers: Vec<bb_core::offer::Offer>,
    pub(crate) never_sent: Vec<bb_core::ai::NeverSentMark>,
    pub(crate) oauth: super::fake_oauth::OAuthState,
    pub(crate) agents: Vec<bb_core::agent::Agent>,
    pub(crate) agent_places:
        std::collections::BTreeMap<bb_core::id::AgentId, crate::agents::AgentPlaces>,
    pub(crate) agent_work: Vec<(bb_core::id::AgentId, super::fake_agents::AgentWork)>,
    pub(crate) work: super::fake_agent_work::FakeAgentWork,
    pub(crate) saved_searches: Vec<bb_core::saved_search::SavedSearch>,
    /// The dashboards, their boxes and their shares (CFG-03).
    pub(crate) dashboards: super::fake_dashboards::Dashboards,
    pub(crate) own_themes: Vec<bb_core::theme::OwnTheme>,
    pub(crate) search_mails: Vec<bb_core::search_mail::SearchMail>,
    /// The records of backups (OPS-07).
    pub(crate) backup_runs: Vec<bb_core::backup::run::BackupRun>,
    /// When each master key was exported, by its ID (SEC-20).
    pub(crate) key_exports: std::collections::BTreeMap<String, Timestamp>,
    pub(crate) backup_encryption_version: i64,
    pub(crate) data_exports: Vec<bb_core::data_export::DataExport>,
    pub(crate) agent_requests: Vec<bb_core::agent_request::AgentRequest>,
    pub(crate) walk: Vec<super::fake_exports::WalkedRow>,
    /// What the job that finishes a removal asked the index to forget, step by step.
    pub(crate) reindexed: Vec<(Vec<bb_core::id::IssueId>, Vec<bb_core::id::CommentId>)>,
    /// How often the job that finishes a removal let go of the old text.
    pub(crate) compactions: u32,
    /// The removals that are not finished, each with its words as the fake seals them (in the
    /// clear: the in-memory store has no key files; the sealing is tested on both databases).
    pub(crate) pending_removals: Vec<(
        bb_core::removal::PendingRemoval,
        bb_core::secret::StoredSecret,
    )>,
    pub(crate) search_columns: Vec<bb_core::saved_search::SearchColumn>,
    pub(crate) search_shares: Vec<bb_core::saved_search::SearchShare>,
    pub(crate) default_lists: Vec<bb_core::saved_search::ProjectDefaultList>,
    pub(crate) timers: Vec<bb_core::time::entry::Timer>,
    pub(crate) time_entries: Vec<bb_core::time::entry::TimeEntry>,
    pub(crate) starter_fields: Vec<bb_core::time::entry::StarterFieldMark>,
    pub(crate) starting_roles_due: Vec<bb_core::technical::TechnicalName>,
    pub(crate) starting_permissions_due: Vec<bb_core::technical::TechnicalName>,
    pub(crate) work_days: Vec<bb_core::working_time::record::StoredDay>,
    pub(crate) usual_days: Vec<(UserId, bb_core::work_times::StoredUsualDays)>,
    pub(crate) shares: Vec<(UserId, ProjectId, bb_core::work_times::Share)>,
    pub(crate) away_times: Vec<bb_core::work_times::record::AwayTime>,
    pub(crate) time_factors: Vec<bb_core::plan::record::IssueTimeFactor>,
    pub(crate) accepted_warnings: Vec<bb_core::plan::record::AcceptedWarning>,
}

/// The state, what was recorded, and the failures a test asked for.
#[derive(Default)]
pub(crate) struct Shared {
    pub(crate) state: State,
    pub(crate) events: Vec<DomainEvent>,
    pub(crate) log: Vec<SecurityEvent>,
    /// How many times the engine asked for the rows of a person at a place.
    pub(crate) policy_loads: usize,
    /// How many reads of any kind the store answered.
    pub(crate) reads: usize,
    /// How many times the policy was read with the levels of its roles, and every project.
    pub(crate) leveled_reads: usize,
    /// The log of tool calls (not part of a change).
    pub(crate) tool_calls: Vec<bb_core::ai::ToolCall>,
    /// The security log cannot be written.
    pub(crate) log_fails: bool,
    /// Changes fail as the database does when it breaks.
    pub(crate) changes_fail: bool,
    /// A group that another request deletes right after the next read of every group: what a
    /// change that judges groups again must find gone.
    pub(crate) group_goes_after_read: Option<bb_core::id::GroupId>,
    /// How many more changes find the database busy past the last try of a write (ADR-0017).
    pub(crate) busy_changes: usize,
    /// After how many more changes one change finds the database busy, once (the middle of a step).
    pub(crate) busy_after: Option<usize>,
    /// The reads of what the engine decides with fail as the database does when it breaks.
    pub(crate) policy_reads_fail: bool,
    /// How many more times the saving of the progress of a run fails.
    pub(crate) progress_failures: usize,
    /// A time factor somebody sets just before or just after the next read of a time factor: it
    /// is stored and the version of its issue counts up, as a request that set it meanwhile would
    /// leave them.
    pub(crate) factor_set_meanwhile: Option<(
        bb_core::plan::record::IssueTimeFactor,
        super::fake_plan::Meanwhile,
    )>,
    /// The searches the store was asked to run, in order.
    pub(crate) searches: Vec<crate::search::SearchRequest>,
    /// What a search finds, in order (`fake_search.rs`).
    pub(crate) search_hits: Vec<crate::search::SearchHit>,
    /// The totals a search finds: its groups and all of them.
    pub(crate) search_totals: crate::search::Totals,
    /// What the totals were asked for, in order.
    pub(crate) totals_asked: Vec<crate::search::TotalsAsked>,
    /// How a search fails, instead of finding anything.
    pub(crate) search_fails: Option<crate::search::SearchFailure>,
}

/// The in-memory store. Cheap to clone; all clones are the same store.
#[derive(Clone, Default)]
pub(crate) struct FakeStore {
    shared: Arc<Mutex<Shared>>,
}

/// The open "transaction" of a change: a copy of the state.
pub(crate) struct Tx {
    pub(crate) state: State,
    /// The events of what a change did besides what its own event says.
    pub(crate) follow_ups: Vec<DomainEvent>,
    /// The entries of the security log the change adds.
    pub(crate) log: Vec<SecurityEvent>,
}

impl FakeStore {
    pub(crate) fn lock(&self) -> MutexGuard<'_, Shared> {
        self.shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The events recorded so far.
    pub(crate) fn event_count(&self) -> usize {
        self.lock().events.len()
    }

    /// The entries of the security log so far.
    pub(crate) fn log_count(&self) -> usize {
        self.lock().log.len()
    }

    /// Makes the security log fail (or work again).
    pub(crate) fn fail_security_log(&self, fails: bool) {
        self.lock().log_fails = fails;
    }

    /// Makes every change fail (or work again): the store breaks while a change is committed.
    pub(crate) fn fail_changes(&self, fails: bool) {
        self.lock().changes_fail = fails;
    }

    /// Deletes `group` right after the next read of every group, as another request would.
    pub(crate) fn delete_group_after_the_next_read(&self, group: bb_core::id::GroupId) {
        self.lock().group_goes_after_read = Some(group);
    }

    /// Makes the next `times` changes find the database busy, as SQLite does when another
    /// connection holds the lock past the last try of a write (ADR-0017).
    pub(crate) fn keep_next_changes_busy(&self, times: usize) {
        self.lock().busy_changes = times;
    }

    /// Lets the next `passing` changes through and makes the one after them find the database
    /// busy, once: an issue in the middle of a step.
    pub(crate) fn keep_a_change_busy_after(&self, passing: usize) {
        self.lock().busy_after = Some(passing);
    }

    /// Makes the reads of what the engine decides with fail (or work again): the store breaks
    /// while a request asks who may do what.
    pub(crate) fn fail_policy_reads(&self, fails: bool) {
        self.lock().policy_reads_fail = fails;
    }

    /// Makes the next `times` savings of the progress of a run fail, as the database does when it
    /// breaks for a while.
    pub(crate) fn fail_many_changes_progress(&self, times: usize) {
        self.lock().progress_failures = times;
    }

    /// Reads from the state.
    pub(crate) fn read<T>(&self, read: impl FnOnce(&State) -> T) -> T {
        let mut shared = self.lock();
        shared.reads += 1;
        read(&shared.state)
    }

    /// How many reads the store answered so far, of any kind.
    pub(crate) fn reads(&self) -> usize {
        self.lock().reads
    }

    /// How many times the policy was read with its levels and every project at once.
    pub(crate) fn leveled_reads(&self) -> usize {
        self.lock().leveled_reads
    }

    /// How many times the engine loaded the rows of a person at a place.
    pub(crate) fn policy_loads(&self) -> usize {
        self.lock().policy_loads
    }
}

impl ChangeStore for FakeStore {
    type Transaction = Tx;
    type Error = FakeError;

    async fn record_changes<'a, T: Send + 'a>(
        &'a self,
        events: &'a [DomainEvent],
        change: impl for<'t> FnOnce(&'t mut Tx) -> BoxFuture<'t, Result<T, FakeError>> + Send + 'a,
    ) -> Result<T, FakeError> {
        let state = {
            let mut shared = self.lock();
            if shared.changes_fail {
                return Err(FakeError::Failed);
            }
            if shared.busy_changes > 0 {
                shared.busy_changes -= 1;
                return Err(FakeError::Busy);
            }
            match shared.busy_after {
                Some(0) => {
                    shared.busy_after = None;
                    return Err(FakeError::Busy);
                }
                Some(left) => shared.busy_after = Some(left - 1),
                None => {}
            }
            shared.state.clone()
        };
        let mut tx = Tx {
            state,
            follow_ups: Vec::new(),
            log: Vec::new(),
        };
        let result = change(&mut tx).await?;
        undeclared_people(&tx.state, events.iter().chain(&tx.follow_ups));
        let mut shared = self.lock();
        // The entries of the security log are part of the change: a log that cannot be written
        // stops it whole.
        if !tx.log.is_empty() && shared.log_fails {
            return Err(FakeError::Failed);
        }
        shared.log.extend(tx.log);
        shared.state = tx.state;
        shared.events.extend(events.iter().cloned());
        shared.events.extend(tx.follow_ups);
        Ok(result)
    }

    async fn read_snapshot<'a, T: Send + 'a>(
        &'a self,
        read: impl for<'t> FnOnce(&'t mut Tx) -> BoxFuture<'t, Result<T, FakeError>> + Send + 'a,
    ) -> Result<T, FakeError> {
        let state = {
            let mut shared = self.lock();
            shared.reads += 1;
            shared.state.clone()
        };
        read(&mut Tx {
            state,
            follow_ups: Vec::new(),
            log: Vec::new(),
        })
        .await
    }
}

/// What a fake store does for a keyset page: the rows after the key, newest first by key, with `skip`
/// rows passed over and at most `limit` taken.
pub(super) fn fake_page<E, T: Ord + Copy>(
    mut rows: Vec<(E, HashedKey<T>)>,
    after: Option<&HashedKey<T>>,
    skip: u64,
    limit: u64,
) -> Vec<(E, HashedKey<T>)> {
    rows.retain(|(_, key)| after.is_none_or(|after| (key.at, &key.hash) < (after.at, &after.hash)));
    rows.sort_by(|(_, one), (_, other)| (other.at, &other.hash).cmp(&(one.at, &one.hash)));
    rows.into_iter()
        .skip(usize::try_from(skip).unwrap_or(usize::MAX))
        .take(usize::try_from(limit).unwrap_or(usize::MAX))
        .collect()
}

/// Stops a test whose change wrote an event that holds a person in a member of its changes that
/// `bb_core::whose::IN_CHANGES` does not declare for the kind of record (ADR-0044): the walk of a
/// person's data would not know what the person is to the event, and *Remove a person* would not
/// scrub the value. A backstop: the walk and the removal find the person by the value wherever it
/// is, and the declarations only say what the person is to the event.
fn undeclared_people<'e>(state: &State, events: impl Iterator<Item = &'e DomainEvent>) {
    for event in events {
        undeclared_people_in(state, event.entity.kind.as_str(), &event.changes);
    }
}

/// The same for the changes of one record of `kind`: of an event, or of a notification about it.
pub(crate) fn undeclared_people_in(
    state: &State,
    kind: &str,
    changes: &[bb_core::event::FieldChange],
) {
    let people: Vec<String> = state
        .people
        .iter()
        .map(|(person, _)| person.id.to_string())
        .collect();
    for change in changes {
        let holds_a_person = [&change.before, &change.after]
            .into_iter()
            .flatten()
            .any(|value| holds_any(value, &people));
        assert!(
            !holds_a_person || bb_core::whose::link_in_changes(kind, &change.field).is_some(),
            "the changes about a `{kind}` hold a person in their member `{}`; declare it in \
             `bb_core::whose::IN_CHANGES` (ADR-0044)",
            change.field
        );
    }
}

/// Whether the value holds one of the IDs, as a text anywhere inside it.
fn holds_any(value: &serde_json::Value, ids: &[String]) -> bool {
    match value {
        serde_json::Value::String(text) => ids.iter().any(|id| id == text),
        serde_json::Value::Array(items) => items.iter().any(|item| holds_any(item, ids)),
        serde_json::Value::Object(members) => members.values().any(|item| holds_any(item, ids)),
        _ => false,
    }
}
