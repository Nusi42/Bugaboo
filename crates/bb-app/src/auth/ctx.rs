//! What every sign-in use case has at hand: the store, the clock, the password hasher, passkeys,
//! the CSRF key and the limit on failed tries, plus what is known about the request.
//!
//! Helpers that need the context are methods of [`Ctx`], not free functions, so the only free
//! `async fn`s that take a `Ctx` are the use cases themselves (ARCH-EVENTS reads them).

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bb_auth::{CsrfKey, Device, DigestKey, LinkKey, Passkeys, PasswordHasher, SecretToken};
use bb_core::event::{Actor, Channel, DomainEvent, EntityRef, FieldChange};
use bb_core::id::{AgentId, EventId, IdSource, RunId, SessionId, UserId};
use bb_core::network::NetworkPrefix;
use bb_core::notification::mail_batch;
use bb_core::sign_in::SecurityAction;
use bb_policy::{Evaluation, Place, Policy};
use jiff::{SignedDuration, Timestamp};

use super::error::{AppError, internal};
use super::limit::FailureLimit;
use super::store::{AuthSettings, AuthStore, SecurityEvent};
use crate::access::Actor as ActingPerson;
use crate::agents::{AgentReach, Hold};
use crate::ai::{AiProvider, NoAiProvider};
use crate::backups::{BackupFiles, NoBackupFiles};
use crate::context::Clock;
use crate::editing::{EditableRecords, NoRecords};
use crate::files::{FileStore, NoFileStore, NoVirusScanner, VirusScanner};
use crate::mailer::{Mailer, NoMailer};
use crate::ports::SetupCodeFile;
use crate::server_log::ServerLogFile;
use crate::status::LogWrites;

/// What is known about the request that is being served.
#[derive(Clone, Debug, Default)]
pub struct RequestInfo {
    /// The client network, shortened.
    pub network: Option<NetworkPrefix>,
    /// The browser and the system.
    pub device: Device,
    /// A read nobody asked for, such as a count that refreshes itself: it does not keep a
    /// session alive (SEC-12).
    pub background: bool,
    /// The run the request works inside (a session of an AI app, an attempt of an agent): every
    /// event of the request carries it. Set by the way in that opened the run, never by a client.
    pub run: Option<RunId>,
    /// The handle with which the call of a tool takes what the entry of its message left
    /// (`McpIdentity::handoff`); set by the MCP server for the calls of one message, never by a client.
    pub handoff: Option<String>,
    /// The program behind the request says that AI wrote the text it sends. Only the word of an
    /// agent of the organization counts (ADR-0029); from anybody else it changes nothing.
    pub ai_wrote: bool,
}

/// Everything the sign-in use cases share. Built once at start-up (`bb-server`).
pub struct AuthServices<S> {
    pub(crate) store: S,
    pub(crate) clock: Arc<dyn Clock + Send + Sync>,
    pub(crate) hasher: PasswordHasher,
    pub(crate) passkeys: Option<Passkeys>,
    pub(crate) csrf: CsrfKey,
    pub(crate) limiter: Arc<dyn FailureLimit>,
    pub(crate) product_name: String,
    pub(crate) log_writes: Arc<LogWrites>,
    pub(crate) setup_code_file: Option<Arc<dyn SetupCodeFile>>,
    pub(crate) records: Arc<dyn EditableRecords>,
    /// The bytes of files (ADR-0032).
    pub(crate) files: Arc<dyn FileStore>,
    /// The virus scanner (ATT-05, ADR-0052).
    pub(crate) scanner: Arc<dyn VirusScanner>,
    /// The backup files (OPS-07, ADR-0046).
    pub(crate) backups: Arc<dyn BackupFiles>,
    /// Whether a backup of this server is being made: one is made at a time.
    pub(crate) backup_running: Arc<AtomicBool>,
    /// The files of *Download my data* (ADR-0044, decision 2).
    pub(crate) exports: Arc<dyn crate::privacy::export::ExportFiles>,
    /// The replay list (ADR-0044, decision 8).
    pub(crate) replay: Arc<dyn crate::privacy::replay::ReplayFile>,
    /// The key the links of downloads are signed under (ATT-07).
    pub(crate) links: LinkKey,
    /// The key of the keyed digest of addresses, names and the secrets of links (M4-F122).
    pub(crate) digests: DigestKey,
    pub(crate) mailer: Arc<dyn Mailer>,
    /// The AI provider (AI-01). Without one, every call is turned away.
    pub(crate) ai: Arc<dyn AiProvider>,
    pub(crate) server_log: Option<Arc<dyn ServerLogFile>>,
    /// The address people reach the server at, which the links in e-mails start with.
    pub(crate) public_url: String,
    /// How long changes to one issue are collected into one e-mail.
    pub(crate) mail_batch: SignedDuration,
    /// When each person last sent a test e-mail, so they cannot send a stream of them.
    pub(crate) test_mail_at: Mutex<HashMap<UserId, Timestamp>>,
    /// When each person last tried the AI provider, for the same reason.
    pub(crate) test_ai_at: Mutex<HashMap<UserId, Timestamp>>,
    /// The calls of AI apps in the last minute, for the limits of a grant and of a person.
    pub(crate) call_rate: super::oauth_rate::CallRate,
    /// The changes of agents in the last minute, for their limits (ADR-0029, decision 9).
    pub(crate) agent_rate: crate::agents::AgentRate,
    /// The questions to the assistant of the last minute and those running, by person.
    pub(crate) assistant_rate: crate::ai::assistant::AssistantRate,
    /// What `mcp_identity` left for the call of the tool of a message, by the handle only that message
    /// has (`access/handoff.rs`).
    pub(crate) agent_handoff: Mutex<HashMap<String, crate::access::Handoff>>,
    /// The agents that wait for work now (ADR-0029, amendment M9).
    pub(crate) work_signal: crate::agent_work::WorkSignal,
}

impl<S> AuthServices<S> {
    /// The services around `store`. `product_name` is what code apps call this server. Without
    /// `passkeys` (the public address has no host name, which browsers need for passkeys) the
    /// passkey routes refuse.
    pub fn new(
        store: S,
        clock: Arc<dyn Clock + Send + Sync>,
        hasher: PasswordHasher,
        passkeys: Option<Passkeys>,
        csrf: CsrfKey,
        limiter: Arc<dyn FailureLimit>,
        product_name: String,
    ) -> Self {
        let links = csrf.link_key();
        let digests = csrf.digest_key();
        Self {
            store,
            clock,
            hasher,
            passkeys,
            csrf,
            limiter,
            product_name,
            log_writes: Arc::new(LogWrites::default()),
            setup_code_file: None,
            records: Arc::new(NoRecords),
            files: Arc::new(NoFileStore),
            scanner: Arc::new(NoVirusScanner),
            backups: Arc::new(NoBackupFiles),
            backup_running: Arc::default(),
            exports: Arc::new(crate::privacy::export::NoExportFiles),
            replay: Arc::new(crate::privacy::replay::ReplayInMemory::default()),
            links,
            digests,
            mailer: Arc::new(NoMailer),
            ai: Arc::new(NoAiProvider),
            server_log: None,
            public_url: String::new(),
            mail_batch: mail_batch(),
            test_mail_at: Mutex::default(),
            test_ai_at: Mutex::default(),
            call_rate: super::oauth_rate::CallRate::default(),
            agent_rate: crate::agents::AgentRate::default(),
            assistant_rate: crate::ai::assistant::AssistantRate::default(),
            agent_handoff: Mutex::default(),
            work_signal: crate::agent_work::WorkSignal::default(),
        }
    }

    /// How many connections the listener holds at once, of which a share may wait for work
    /// ([`crate::agent_work::WAITING_SHARE_OF_CONNECTIONS`]), and how time passes. Without it, no
    /// call of *Wait for work* waits.
    #[must_use]
    pub fn with_waiting(
        mut self,
        connections: usize,
        pause: Arc<dyn crate::agent_work::Pause>,
    ) -> Self {
        self.work_signal = crate::agent_work::WorkSignal::for_connections(connections, pause);
        self
    }

    /// Ends every wait for work, because the server stops: no call keeps the stop waiting for its
    /// seconds.
    pub fn end_waits(&self) {
        self.work_signal.ring_all();
    }

    /// The store of the bytes of files (ADR-0032). Without one, every call that touches a file
    /// fails.
    #[must_use]
    pub fn with_files(mut self, files: Arc<dyn FileStore>) -> Self {
        self.files = files;
        self
    }

    /// The virus scanner (ATT-05, ADR-0052). Without one, a file that waits for its check goes on
    /// waiting.
    #[must_use]
    pub fn with_scanner(mut self, scanner: Arc<dyn VirusScanner>) -> Self {
        self.scanner = scanner;
        self
    }

    /// The backup files (OPS-07, ADR-0046). Without them, listing and creating backups fails.
    #[must_use]
    pub fn with_backups(mut self, backups: Arc<dyn BackupFiles>) -> Self {
        self.backups = backups;
        self
    }

    /// Where the files of *Download my data* are kept. Without it, every export fails.
    #[must_use]
    pub fn with_exports(mut self, exports: Arc<dyn crate::privacy::export::ExportFiles>) -> Self {
        self.exports = exports;
        self
    }

    /// Where the replay list is kept (ADR-0044, decision 8). Without it, the list is kept in
    /// memory.
    #[must_use]
    pub fn with_replay_list(mut self, replay: Arc<dyn crate::privacy::replay::ReplayFile>) -> Self {
        self.replay = replay;
        self
    }

    /// The kinds of record that can be locked, drafted and watched besides the ones `bb-app`
    /// keeps (ADR-0019). The program adds issues here when they exist.
    #[must_use]
    pub fn with_records(mut self, records: Arc<dyn EditableRecords>) -> Self {
        self.records = records;
        self
    }

    /// The adapter that sends e-mail (ADR-0033 §3). Without one, every e-mail is turned away.
    #[must_use]
    pub fn with_mailer(mut self, mailer: Arc<dyn Mailer>) -> Self {
        self.mailer = mailer;
        self
    }

    /// The adapter that calls the AI provider (AI-01). Without one, every call is turned away.
    #[must_use]
    pub fn with_ai_provider(mut self, ai: Arc<dyn AiProvider>) -> Self {
        self.ai = ai;
        self
    }

    /// The log file of a server that runs without a console, which a job starts a new file of
    /// when it is big (M1-F61).
    #[must_use]
    pub fn with_server_log(mut self, file: Arc<dyn ServerLogFile>) -> Self {
        self.server_log = Some(file);
        self
    }

    /// The address people reach the server at (`https://bugaboo.example.com`): the links in
    /// e-mails start with it, and the sign-in of AI apps names it. Every server is built with one;
    /// the address a request names is never used in its place.
    #[must_use]
    pub fn with_public_url(mut self, public_url: impl Into<String>) -> Self {
        self.public_url = public_url.into();
        self
    }

    /// How long changes to one issue wait for each other before one e-mail goes (M4-Q6); five
    /// minutes unless the server is started with another time.
    #[must_use]
    pub fn with_mail_batch(mut self, wait: SignedDuration) -> Self {
        self.mail_batch = wait;
        self
    }

    /// The file that holds the setup code of a server without a console, which the use case that
    /// makes the first administrator removes (AUTH-09, M1-F58).
    #[must_use]
    pub fn with_setup_code_file(mut self, file: Arc<dyn SetupCodeFile>) -> Self {
        self.setup_code_file = Some(file);
        self
    }

    /// How many entries of the security log were written, and how many could not be, since the
    /// server started. The status page reads it.
    #[must_use]
    pub fn log_writes(&self) -> Arc<LogWrites> {
        Arc::clone(&self.log_writes)
    }

    /// The context of one request. Its evaluations of who may do what live as long as the
    /// context does: a request, never longer (ADR-0025, decision 3).
    #[must_use]
    pub fn ctx(&self, request: RequestInfo) -> Ctx<'_, S> {
        let run = request.run;
        Ctx {
            services: self,
            request,
            evaluations: Mutex::default(),
            policies: Mutex::default(),
            via_key: AtomicBool::new(false),
            change_due: AtomicBool::new(false),
            change_pending: Mutex::default(),
            channel: Mutex::default(),
            acting_agent: Mutex::default(),
            accepting: Mutex::default(),
            run: Mutex::new(run),
            marks: Mutex::default(),
            agent_reach: Mutex::default(),
            agent_holds: Mutex::default(),
            agent_actor: Mutex::default(),
            image_hosts: Mutex::default(),
            known: Known::default(),
            acting: None,
            reason: Mutex::default(),
            for_ai: Mutex::default(),
            withheld_of_actor: Mutex::default(),
        }
    }

    /// The context of a background job that makes changes as `actor`, the person who asked for
    /// them: the use cases it runs take the actor from here and not from a session, which a job
    /// does not have. Only a job that a signed-in request queued gets one (`many-changes`), with the
    /// person it stored.
    #[must_use]
    pub(crate) fn ctx_acting_as(&self, actor: ActingPerson) -> Ctx<'_, S> {
        Ctx {
            acting: Some(actor),
            ..self.ctx(RequestInfo::default())
        }
    }

    /// Whether `presented` (the `x-csrf-token` header) is the token of the session behind
    /// `session_token` (the cookie). Anything that is not a session secret is `false`.
    #[must_use]
    pub fn csrf_matches(&self, session_token: &str, presented: &str) -> bool {
        SecretToken::parse(session_token)
            .is_some_and(|session| self.csrf.verify(&session, presented))
    }
}

/// What a request has read to decide for a person at any place, by person: their rows, roles and
/// levels.
pub(crate) type Policies = Mutex<HashMap<UserId, Arc<Policy>>>;

/// The evaluations a request has made, by person and place.
pub(crate) type Evaluations = Mutex<HashMap<(UserId, Place), Arc<Evaluation>>>;

/// Takes the lock of a read-once cache (the people, the handles, the names, the workflows, the
/// offers a request has read) or of a small state of a request. The one way to treat a poisoned
/// lock: these hold values that were only ever whole insertions of what the store said, so after a
/// panic elsewhere the value is as good as before, and a read goes on from it. Never read a cache
/// with `.lock().ok()`, which would answer from the store again silently, nor with `.unwrap()`.
pub fn locked<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The names of the things of one kind (groups, roles), read once for a request.
pub(crate) type NamesRead<Id> = Mutex<Option<Arc<Vec<(Id, String)>>>>;

/// What a request looks up once. A page of comments names the same few people, handles and issues
/// again and again; the context remembers the answers for the length of the request (and no
/// longer), so a page runs as many statements for forty comments as for four.
#[derive(Default)]
pub(crate) struct Known {
    /// The people looked up by ID; `None` for a person who is not there.
    pub(crate) people: Mutex<HashMap<UserId, Option<bb_core::person::KnownPerson>>>,
    /// The label of the first role of a person at a place, for a viewer who sees people by their
    /// role: filled for the people of a page in one read (`None` for a person with no role there).
    pub(crate) role_labels: Mutex<HashMap<(UserId, Place), Option<String>>>,
    /// What the handle of a mention named, for a reader of an issue or a page at a level of
    /// *Mentions*.
    pub(crate) handles: Mutex<
        HashMap<
            (bb_core::id::EntityId, bb_core::access::PeopleLevel, String),
            Option<crate::comments::Named>,
        >,
    >,
    /// The line of the issue an ID in a text names, for a reader who sees it; none for one who
    /// does not, or for an ID that names nothing (`chips.rs`).
    pub(crate) issue_ids: Mutex<HashMap<(UserId, String), Option<crate::relations::IssueLine>>>,
    /// The names of the groups and of the roles, read once for all the handles of a request.
    pub(crate) group_names: NamesRead<bb_core::id::GroupId>,
    pub(crate) role_names: NamesRead<bb_core::id::RoleId>,
    /// Where workflows are used and the workflows, read once for the request.
    pub(crate) workflows: Mutex<Option<Arc<crate::workflows::WorkflowDirectory>>>,
    /// The name of an issue type that a project does not use, for the notes of a preview of many
    /// moves: read once for each type and project, not for each issue.
    pub(crate) types_not_used:
        Mutex<HashMap<(bb_core::id::IssueTypeId, bb_core::id::ProjectId), Option<String>>>,
    /// The issue types and the groups of labels in use on the issues the person reads, for the rule
    /// of what they may know (`offers/known.rs`), read once for the request.
    /// Each is kept for the person it was read for and never served to another.
    pub(crate) used_types: Mutex<HashMap<UserId, Arc<Vec<bb_core::id::IssueTypeId>>>>,
    pub(crate) used_groups: Mutex<HashMap<UserId, Arc<Vec<bb_core::id::LabelGroupId>>>>,
    /// Every issue type, read once for the request: the lines of issues, the rule of what a person
    /// may know and the history all take their types from it.
    pub(crate) issue_types: Mutex<Option<Arc<Vec<bb_core::issue::IssueType>>>>,
    /// The definitions of the own fields with their scopes and choices, read once for the request;
    /// a use case that changes a definition writes through `Ctx::record_change` of the fields, which drops them.
    pub(crate) field_catalogue: Mutex<Option<Arc<Vec<crate::fields::Definition>>>>,
    /// What the request read of the projects; a use case that changes a project writes through
    /// `Ctx::record_change`, which drops it. Boxed, so a context that never asks costs a pointer.
    pub(crate) projects: Box<Mutex<KnownProjects>>,
    /// The groups people are in, for the rule *Who can do it* of a status change.
    pub(crate) person_groups: Mutex<HashMap<UserId, Arc<Vec<bb_core::id::GroupId>>>>,
    /// Issues found by their address ahead of the work on them, with the values of their own
    /// fields read in one go: the preview of a change to many issues reads its selection so
    /// (`Ctx::read_ahead`). A read-only request fills it, so nothing it holds goes stale.
    pub(crate) ahead: Mutex<Option<Box<crate::issues::ReadAhead>>>,
}

/// The projects that the short names of issue addresses named, and the chains of projects, read
/// once for the request (every issue of a selection of many asks for them).
#[derive(Default)]
pub(crate) struct KnownProjects {
    pub(crate) by_address: HashMap<bb_core::project::ShortName, Option<crate::projects::Found>>,
    pub(crate) chains: HashMap<bb_core::id::ProjectId, Vec<bb_core::id::ProjectId>>,
    /// The projects looked up by ID, as they were when the request first asked; `None` for a
    /// project that is not there.
    pub(crate) by_id: HashMap<bb_core::id::ProjectId, Option<bb_core::project::Project>>,
}

/// The services plus the request, which is what a use case takes.
///
/// The context lives for one request. It holds the evaluations of the policy engine made during
/// the request (the per-request cache of ADR-0025, decision 3); nothing is kept across requests,
/// so a role taken away counts from the next request.
pub struct Ctx<'a, S> {
    pub(crate) services: &'a AuthServices<S>,
    pub(crate) request: RequestInfo,
    pub(crate) evaluations: Evaluations,
    /// What the engine decides every place of a person from (their rows, roles and levels),
    /// read once for the request; nothing is kept across requests, like the evaluations.
    pub(crate) policies: Policies,
    /// The request came with an access key, so what it changes is recorded as made through the
    /// API (the channel of its events).
    pub(crate) via_key: AtomicBool,
    /// The request makes a change that an agent's limits have not counted yet (`expect_change`).
    pub(crate) change_due: AtomicBool,
    /// The agent whose change the request is making and the limits have not counted yet.
    pub(crate) change_pending: Mutex<Option<AgentId>>,
    /// The channel the request was made through when it is not decided by how the person signed
    /// in: *Apply* of the assistant saves through `assistant`, an AI app through `mcp`.
    pub(crate) channel: Mutex<Option<Channel>>,
    /// The request came with the key of an agent: the agent and the person responsible for it.
    /// What the request changes is recorded as made by the agent (AI-30), in the one place that
    /// makes events ([`Self::event_maker`]), so no use case can record the agent as its person.
    pub(crate) acting_agent: Mutex<Option<(AgentId, UserId)>>,
    /// The issue whose status the system moves because an attempt was accepted by itself (ADR-0029,
    /// decision 6): the one change an agent makes without having ticked *change the status*.
    pub(crate) accepting: Mutex<Option<bb_core::id::IssueId>>,
    /// The run the request works inside (a session of an AI app, an attempt of an agent, a change
    /// to many issues): every event of the request carries it, made in the one place that makes
    /// events ([`Self::event_maker`]).
    pub(crate) run: Mutex<Option<RunId>>,
    /// The marks of AI-written texts the request has read, for the texts of a page at once.
    pub(crate) marks: Mutex<crate::runs::Marks>,
    /// Where each agent the request asked about has work, read once.
    pub(crate) agent_reach: Mutex<HashMap<AgentId, Arc<AgentReach>>>,
    /// What each agent holds on each issue the request asked about (every issue an agent reads
    /// asks whether it is part of its work), read once for all the issues asked together; `None`
    /// for an issue the agent does not reach.
    pub(crate) agent_holds: Mutex<HashMap<(AgentId, bb_core::id::IssueId), Option<Hold>>>,
    /// The actor an agent's key made in this request, with the text of the key: the request asks who
    /// acts in the tool call and again in the use case the tool runs, and the key is looked up, its
    /// owner and the rights of the agent read once (M7-F127). Only the key of an agent is kept.
    pub(crate) agent_actor: Mutex<Option<(String, crate::access::Actor)>>,
    /// The hosts images in text may come from, read from the setting once for the request (a page
    /// of comments asks for them once for each comment).
    pub(crate) image_hosts: Mutex<Option<Vec<String>>>,
    /// What the request has looked up once and is asked for again for every comment of a page
    /// (PERF-05): people by ID, what a handle names, whether an issue ID in a text is shown.
    pub(crate) known: Known,
    /// The person a background job makes its changes as; none for a request, which has a session or
    /// an access key to tell who asks.
    pub(crate) acting: Option<ActingPerson>,
    /// The reason the events of the changes made now carry, set by a job for the issue it works on
    /// (`many-changes`); none for a request.
    pub(crate) reason: Mutex<Option<String>>,
    /// What is kept from AI while the request runs a tool for the assistant, an AI app or an agent:
    /// what it reads of documents is read by AI ([`Self::reads_for_ai`]).
    pub(crate) for_ai: Mutex<Option<crate::ai::Withheld>>,
    /// What is kept from an agent or an AI app that reads documents on the routes, read once for
    /// the request, by the kind of caller it was read for.
    pub(crate) withheld_of_actor: Mutex<Option<(bb_core::ai::ToolCaller, crate::ai::Withheld)>>,
}

/// While it lives, the request reads documents as AI ([`Ctx::read_for_ai`]).
pub(crate) struct ReadingForAi<'a> {
    mark: &'a Mutex<Option<crate::ai::Withheld>>,
    before: Option<crate::ai::Withheld>,
}

impl Drop for ReadingForAi<'_> {
    fn drop(&mut self) {
        *locked(self.mark) = self.before.take();
    }
}

/// Makes IDs from the clock of the context and its random bytes ([`Clock::random`]).
struct ClockIds<'a>(&'a (dyn Clock + Send + Sync));

impl IdSource for ClockIds<'_> {
    fn now(&mut self) -> Timestamp {
        self.0.now()
    }

    fn random(&mut self) -> [u8; 16] {
        self.0.random()
    }
}

/// Makes IDs from a clock it owns and its random bytes ([`Clock::random`]).
struct OwnedClockIds(Arc<dyn Clock + Send + Sync>);

impl IdSource for OwnedClockIds {
    fn now(&mut self) -> Timestamp {
        self.0.now()
    }

    fn random(&mut self) -> [u8; 16] {
        self.0.random()
    }
}

/// Makes the events of one request: its actor, its channel and the clock of the context.
#[derive(Clone)]
pub(crate) struct EventMaker {
    clock: Arc<dyn Clock + Send + Sync>,
    actor: Actor,
    channel: Channel,
    reason: Option<String>,
    run: Option<RunId>,
}

impl EventMaker {
    /// The event of a change to the record `entity`.
    pub(crate) fn create(
        &self,
        entity: EntityRef,
        changes: Vec<FieldChange>,
    ) -> Result<DomainEvent, bb_core::id::IdError> {
        let mut ids = ClockIds(self.clock.as_ref());
        Ok(DomainEvent {
            id: EventId::generate(&mut ids)?,
            time: self.clock.now(),
            actor: self.actor,
            channel: self.channel,
            entity,
            changes,
            reason: self.reason.clone(),
            run: self.run,
        })
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// Lets a person send a test e-mail if they did not send one in the last
    /// `TEST_EMAIL_EVERY_SECONDS` seconds, and notes the moment.
    ///
    /// # Errors
    /// `Limited` with the seconds to wait.
    pub(crate) fn reserve_test_email(&self, person: UserId) -> Result<(), AppError> {
        self.reserve_try(
            &self.services.test_mail_at,
            bb_core::mail::TEST_EMAIL_EVERY_SECONDS,
            person,
        )
    }

    /// Lets a person try the AI provider if they did not try it in the last
    /// `TRY_EVERY_SECONDS` seconds, and notes the moment.
    ///
    /// # Errors
    /// `Limited` with the seconds to wait.
    pub(crate) fn reserve_ai_try(&self, person: UserId) -> Result<(), AppError> {
        self.reserve_try(
            &self.services.test_ai_at,
            bb_core::ai::TRY_EVERY_SECONDS,
            person,
        )
    }

    /// One try in `every_seconds` seconds for a person, kept in `tried`.
    fn reserve_try(
        &self,
        tried: &Mutex<HashMap<UserId, Timestamp>>,
        every_seconds: i64,
        person: UserId,
    ) -> Result<(), AppError> {
        let now = self.now();
        let every = SignedDuration::from_secs(every_seconds);
        let mut sent = locked(tried);
        // Only the last few seconds matter: the others are forgotten, so the map stays small.
        sent.retain(|_, at| at.checked_add(every).is_ok_and(|until| until > now));
        if let Some(at) = sent.get(&person)
            && let Ok(until) = at.checked_add(every)
        {
            let wait = until.as_second().saturating_sub(now.as_second());
            return Err(AppError::Limited {
                retry_after: u64::try_from(wait).unwrap_or(1).max(1),
            });
        }
        sent.insert(person, now);
        Ok(())
    }

    pub(crate) const fn store(&self) -> &S {
        &self.services.store
    }

    /// The store of the bytes of files.
    pub(crate) fn files(&self) -> &dyn FileStore {
        self.services.files.as_ref()
    }

    pub(crate) fn scanner(&self) -> &dyn VirusScanner {
        self.services.scanner.as_ref()
    }

    pub(crate) fn exports(&self) -> &dyn crate::privacy::export::ExportFiles {
        self.services.exports.as_ref()
    }

    pub(crate) fn now(&self) -> Timestamp {
        self.services.clock.now()
    }

    /// Fresh IDs.
    pub(crate) fn new_session_id(&self) -> SessionId {
        SessionId::generate(&mut ClockIds(self.services.clock.as_ref()))
    }

    /// Fresh IDs of any kind.
    pub(crate) fn ids(&self) -> impl IdSource + '_ {
        ClockIds(self.services.clock.as_ref())
    }

    /// Fresh IDs of any kind from a source that owns its clock, for a change that makes IDs
    /// inside the transaction (its closure cannot borrow the context).
    pub(crate) fn owned_ids(&self) -> impl IdSource + Send + 'static {
        OwnedClockIds(Arc::clone(&self.services.clock))
    }

    /// The domain event of a change by `actor` to the record `entity`. Credentials never go in
    /// `changes`.
    pub(crate) fn event(
        &self,
        actor: Actor,
        entity: EntityRef,
        changes: Vec<FieldChange>,
    ) -> Result<DomainEvent, AppError> {
        self.event_maker(actor)
            .create(entity, changes)
            .map_err(|error| AppError::Internal(error.to_string()))
    }

    /// What makes events of this request by `actor` inside a change, which cannot borrow the
    /// context (a change that does more than its own event says, one event for each thing).
    pub(crate) fn event_maker(&self, actor: Actor) -> EventMaker {
        let actor = match (actor, *locked(&self.acting_agent)) {
            (Actor::Person(person), Some((agent, owner))) if person == owner => {
                Actor::of_agent(agent, person)
            }
            (actor, _) => actor,
        };
        // Only a program that works as an agent of the organization says whether AI wrote what it
        // sends: for everybody else the server knows (ADR-0029, COMP-08).
        let of_the_organization = matches!(actor, Actor::Agent { person: None, .. });
        let channel = locked(&self.channel).unwrap_or_else(|| {
            if self.via_key.load(Ordering::Relaxed) {
                Channel::Api
            } else {
                Channel::Ui
            }
        });
        EventMaker {
            clock: Arc::clone(&self.services.clock),
            actor,
            channel: if of_the_organization && self.request.ai_wrote {
                Channel::AiProgram
            } else {
                channel
            },
            reason: locked(&self.reason).clone(),
            run: *locked(&self.run),
        }
    }

    /// The request comes through MCP: what it changes is recorded with the channel `mcp` (and in
    /// the run of the session of the app, which the request brings: `RequestInfo::run`).
    pub(crate) fn enter_mcp(&self) {
        self.act_through(Some(Channel::Mcp));
    }

    /// Makes the events of the changes that follow carry `run`, until it is set again or taken
    /// away with `None`.
    pub(crate) fn set_run(&self, run: Option<RunId>) {
        *locked(&self.run) = run;
    }

    /// Makes the events of the changes that follow carry `channel`, until it is set again; none
    /// leaves the channel to how the person signed in.
    pub(crate) fn act_through(&self, channel: Option<Channel>) {
        *locked(&self.channel) = channel;
    }

    /// Makes what the request reads read by AI, with what is kept from AI, for as long as the
    /// guard lives: a tool of the assistant runs with the person's session, so the actor alone
    /// does not say it. Dropping the guard puts back what was there before, so the request reads as
    /// its person again once the tool has returned.
    #[must_use = "the request reads for AI only while the guard lives"]
    pub(crate) fn read_for_ai(&self, withheld: crate::ai::Withheld) -> ReadingForAi<'_> {
        let before = locked(&self.for_ai).replace(withheld);
        ReadingForAi {
            mark: &self.for_ai,
            before,
        }
    }

    /// What is kept from AI when the request reads for AI; none when a person reads.
    pub(crate) fn reads_for_ai(&self) -> Option<crate::ai::Withheld> {
        locked(&self.for_ai).clone()
    }

    /// Makes the events of the changes that follow carry `reason`, until it is set again.
    pub(crate) fn set_reason(&self, reason: Option<String>) {
        *locked(&self.reason) = reason;
    }

    /// Writes an entry into the security log. A log that cannot be written is reported in the
    /// server log and counted (the status page shows the count, M1-F40) but does not undo or
    /// refuse what already happened (the decision of M1, SEC-15).
    pub(crate) async fn note(
        &self,
        action: SecurityAction,
        person: Option<UserId>,
        subject: Option<EntityRef>,
    ) {
        let event = self.security_event(action, person, subject);
        let written = self.store().append_security_log(&event).await;
        self.log_written(&event, written);
    }

    /// An entry of the security log about this request: now, from its network. An agent of the
    /// organization is no person, so an entry about what it did names only its subject.
    pub(crate) fn security_event(
        &self,
        action: SecurityAction,
        person: Option<UserId>,
        subject: Option<EntityRef>,
    ) -> SecurityEvent {
        SecurityEvent {
            time: self.now(),
            person: person.and_then(UserId::person),
            action,
            subject,
            network: self.request.network.clone(),
        }
    }

    /// Counts a write of the security log for the status page, and reports one that failed in
    /// the server log (see [`Self::note`]).
    pub(crate) fn log_written(&self, event: &SecurityEvent, written: Result<(), S::Error>) {
        self.services.log_writes.record(written.is_ok());
        if let Err(error) = written {
            // IDs only: who and what it was about, never a secret or a name.
            tracing::error!(
                action = event.action.code(),
                person = ?event.person,
                subject_kind = event.subject.as_ref().map(|subject| subject.kind.as_str()),
                subject_id = ?event.subject.as_ref().map(|subject| subject.id),
                cause = %S::describe(&error),
                "the security log could not be written"
            );
        }
    }

    /// The settings sign-in depends on.
    pub(crate) async fn settings(&self) -> Result<AuthSettings, AppError> {
        self.store()
            .auth_settings()
            .await
            .map_err(|error| internal::<S>(&error))
    }

    /// The client network as text, for the pools of waiting passkey challenges.
    pub(crate) fn network_name(&self) -> Option<String> {
        self.request.network.as_ref().map(ToString::to_string)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::locked;

    #[test]
    fn a_cache_whose_lock_a_panic_poisoned_is_read_like_any_other() {
        let cache = Arc::new(Mutex::new(vec![1_u8]));
        let held = Arc::clone(&cache);
        let panicked = std::thread::spawn(move || {
            let _guard = held.lock();
            std::panic::resume_unwind(Box::new("a panic while the lock is held"));
        })
        .join();
        assert!(panicked.is_err());
        assert!(cache.is_poisoned());
        locked(&cache).push(2);
        assert_eq!(*locked(&cache), [1, 2]);
    }
}
