//! One complete server without a socket, for the tests of the sign-in flows.

use bb_app::auth::AccountStore as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use bb_ai::FakeAiProvider;
use bb_api::FailureLimits;
use bb_app::access::Permission;
use bb_app::access::PolicyStore as _;
use bb_app::auth::{
    AcceptInvitation, AppError, AuthApi, AuthServices, AuthenticateQuery, CompleteSetup,
    CreateInvitation, RequestInfo, SignIn, Started,
};
use bb_app::context::Clock;
use bb_app::context::SystemIds;
use bb_app::editing::EditableRecords;
use bb_app::first_start::first_start;
use bb_app::mailer::FakeMailer;
use bb_auth::{CsrfKey, Passkeys, PasswordHasher, RelyingParty};
use bb_core::ErrorCode;
use bb_core::event::{Actor, Channel, DomainEvent, EntityKind, EntityRef};
use bb_core::id::{EntityId, EventId, GroupId, RoleId, UserId};
use bb_core::settings::{AGENTS_ENABLED, AI_APPS_ENABLED, SettingValue};
use bb_core::technical::TechnicalName;
use bb_files::{PreviewCommand, StoredFiles};
use bb_store::{AuthStorage, Database, LogSeal, SettingChange};
use bb_testing::{Failure, TestDatabase};
use jiff::Timestamp;

pub(crate) use bb_dev_words::accounts::{CLOCK_START, OTHER_PASSWORD, PASSWORD, PUBLIC_URL};
/// The start of the clock of the tests: 2027-01-15 08:00:00 UTC.
const START: i64 = CLOCK_START;

/// A clock the test moves by hand.
#[derive(Debug)]
pub(super) struct TestClock(AtomicI64);

impl TestClock {
    pub(super) fn advance(&self, seconds: i64) {
        self.0.fetch_add(seconds, Ordering::SeqCst);
    }
}

impl Clock for TestClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_second(self.0.load(Ordering::SeqCst)).unwrap_or_default()
    }
}

/// How long the client of the virus scanner waits in the tests, for a fake daemon that hangs.
pub(super) const SCANNER_LIMIT: Duration = Duration::from_secs(2);

/// A server built from the real parts, on the test database.
pub(super) struct Rig {
    pub(super) database: Database,
    pub(super) storage: AuthStorage,
    pub(super) services: Arc<AuthServices<AuthStorage>>,
    pub(super) clock: Arc<TestClock>,
    pub(super) seal: LogSeal,
    /// What the server would have sent by e-mail.
    pub(super) mailer: FakeMailer,
    pub(super) ai: FakeAiProvider,
    /// The setup code of the first start, as the console would show it.
    pub(super) setup_code: String,
    /// Keeps the key files and the anchor file of the log alive.
    pub(super) folder: tempfile::TempDir,
    /// The fake S3-compatible server that holds the files, when the rig keeps them there.
    pub(super) s3: Option<bb_testing::s3::FakeS3>,
}

/// Where a rig keeps its files.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FilesIn {
    /// The files folder of the rig's own data folder.
    ThisComputer,
    /// A fake S3-compatible server (ATT-06).
    S3,
}

/// How many failed password tries per account and minute a rig allows before it makes the person
/// wait (SEC-14): a test that is not about the limit takes the default, one that runs into the
/// limit takes `Few`, one that must never run into it takes `Unreached`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tries {
    /// What the server ships with.
    Default,
    /// More than the default, for a test that fails to sign in many times on purpose.
    Roomy,
    /// A few, so the test reaches the limit quickly.
    Few,
    /// So many that the limit is never reached.
    Unreached,
    /// This many, for a test of one exact number.
    Exactly(u32),
    /// A few a minute and a few a day at an account from networks it never signed in from, so the
    /// test reaches the limit of the day quickly.
    FewADay,
}

impl Tries {
    const fn per_minute(self) -> u32 {
        match self {
            Self::Default => bb_api::DEFAULT_SIGN_IN_FAILURES_PER_MINUTE,
            Self::Roomy => 50,
            Self::Few | Self::FewADay => 3,
            Self::Unreached => 100_000,
            Self::Exactly(tries) => tries,
        }
    }

    /// The tries at an account a day from networks it never signed in from.
    pub(super) const fn a_day(self) -> u32 {
        match self {
            Self::FewADay => 5,
            Self::Unreached => u32::MAX,
            Self::Default | Self::Roomy | Self::Few | Self::Exactly(_) => {
                bb_api::ACCOUNT_TRIES_A_DAY
            }
        }
    }
}

/// Whether the server has passkeys (a server reached by an IP address has none).
#[derive(Clone, Copy, PartialEq, Eq)]
enum PasskeySupport {
    Available,
    Missing,
}

/// Whether the first start (the starting roles and the setup code) was made.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FirstStart {
    Made,
    Left,
}

/// How long a writer of SQLite waits for the lock before the database answers that it is busy.
#[derive(Clone, Copy, PartialEq, Eq)]
enum WriterWait {
    /// What the program waits.
    Shipped,
    /// This long, for a test of a write that meets the upkeep and must not wait the whole time.
    Short(Duration),
}

/// What a rig is made of.
#[derive(Clone, Copy)]
struct Shape {
    tries: Tries,
    passkeys: PasskeySupport,
    first_start: FirstStart,
    writer_wait: WriterWait,
    files: FilesIn,
}

impl Shape {
    const NEW: Self = Self {
        tries: Tries::Default,
        passkeys: PasskeySupport::Available,
        first_start: FirstStart::Made,
        writer_wait: WriterWait::Shipped,
        files: FilesIn::ThisComputer,
    };
}

impl Rig {
    /// Every file below a folder of the files, as the disk has them.
    pub(super) fn files_on_disk(&self, folder: &str) -> Vec<std::path::PathBuf> {
        fn walk(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            let Ok(entries) = std::fs::read_dir(folder) else {
                return;
            };
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    walk(&entry.path(), found);
                } else {
                    found.push(entry.path());
                }
            }
        }
        let mut found = Vec::new();
        walk(
            &self.folder.path().join(bb_files::FILES_FOLDER).join(folder),
            &mut found,
        );
        found
    }
}

impl Rig {
    /// Waits until every mark that a use left on a session is made. The marks are made on their
    /// own, so a test that moves the clock far right after a request waits for them first: the
    /// mark belongs to the moment of the use.
    pub(crate) async fn touches_done(&self) {
        let waited = tokio::time::timeout(Duration::from_mins(1), async {
            while self.storage.touches_pending() > 0 {
                tokio::task::yield_now().await;
            }
        })
        .await;
        assert!(waited.is_ok(), "a mark of a session never ended");
    }

    /// A server with the default number of failed tries allowed.
    pub(super) async fn start(db: &TestDatabase) -> Result<Self, Failure> {
        Self::start_new(db, Shape::NEW).await
    }

    /// A server with AI apps and agents switched on, as an administrator does (both start off).
    pub(super) async fn start_with_ai_apps_and_agents(db: &TestDatabase) -> Result<Self, Failure> {
        let rig = Self::start(db).await?;
        rig.turn_ai_apps_and_agents_on().await?;
        Ok(rig)
    }

    /// A server that keeps its files in S3-compatible storage (a fake server, ATT-06).
    pub(super) async fn start_in_s3(db: &TestDatabase) -> Result<Self, Failure> {
        Self::start_new(
            db,
            Shape {
                files: FilesIn::S3,
                ..Shape::NEW
            },
        )
        .await
    }

    /// A server that allows `tries` failed tries per account and minute.
    pub(super) async fn start_with(db: &TestDatabase, tries: Tries) -> Result<Self, Failure> {
        Self::start_new(
            db,
            Shape {
                tries,
                ..Shape::NEW
            },
        )
        .await
    }

    /// A server whose writers wait only `busy_timeout` for SQLite's write lock.
    pub(super) async fn start_with_busy_timeout(
        db: &TestDatabase,
        busy_timeout: Duration,
    ) -> Result<Self, Failure> {
        let shape = Shape {
            writer_wait: WriterWait::Short(busy_timeout),
            ..Shape::NEW
        };
        Self::start_new(db, shape).await
    }

    /// A server without passkeys.
    pub(super) async fn start_without_passkeys(db: &TestDatabase) -> Result<Self, Failure> {
        let shape = Shape {
            passkeys: PasskeySupport::Missing,
            ..Shape::NEW
        };
        Self::start_new(db, shape).await
    }

    async fn start_new(db: &TestDatabase, shape: Shape) -> Result<Self, Failure> {
        let rig = Self::build(db, shape).await?;
        if rig.setup_code.is_empty() {
            return Err("no setup code on a new database".into());
        }
        Ok(rig)
    }

    /// A server on a database that somebody set up already (an upgraded one): no setup code.
    pub(super) async fn start_upgraded(db: &TestDatabase) -> Result<Self, Failure> {
        Self::build(db, Shape::NEW).await
    }

    /// A server on a new database that has not had its first start: no starting roles, no setup
    /// code. The test makes the first start itself (two servers starting together).
    pub(super) async fn start_unstarted(db: &TestDatabase) -> Result<Self, Failure> {
        let shape = Shape {
            first_start: FirstStart::Left,
            ..Shape::NEW
        };
        Self::build(db, shape).await
    }

    /// A server that also knows other kinds of record (the notes of the tests of editing).
    pub(super) async fn start_with_records(
        db: &TestDatabase,
        records: Arc<dyn EditableRecords>,
    ) -> Result<Self, Failure> {
        let rig = Self::build_with(db, Shape::NEW, Some(records)).await?;
        if rig.setup_code.is_empty() {
            return Err("no setup code on a new database".into());
        }
        Ok(rig)
    }

    async fn build(db: &TestDatabase, shape: Shape) -> Result<Self, Failure> {
        Self::build_with(db, shape, None).await
    }

    /// The same server started again on the same database with the same key files, as after a
    /// stop of the program: the clock, the mailer and everything held in memory are new.
    pub(super) async fn restarted(&self, db: &TestDatabase) -> Result<Self, Failure> {
        let folder = tempfile::tempdir()?;
        let copy = |from: &std::path::Path, to: &std::path::Path| -> Result<(), Failure> {
            std::fs::create_dir_all(to)?;
            for entry in std::fs::read_dir(from)? {
                let entry = entry?;
                std::fs::copy(entry.path(), to.join(entry.file_name()))?;
            }
            Ok(())
        };
        copy(
            &self.folder.path().join("keys"),
            &folder.path().join("keys"),
        )?;
        copy(
            &self.folder.path().join("logs"),
            &folder.path().join("logs"),
        )?;
        Self::build_in(db, Shape::NEW, None, folder).await
    }

    async fn build_with(
        db: &TestDatabase,
        shape: Shape,
        records: Option<Arc<dyn EditableRecords>>,
    ) -> Result<Self, Failure> {
        Self::build_in(db, shape, records, tempfile::tempdir()?).await
    }

    async fn build_in(
        db: &TestDatabase,
        shape: Shape,
        records: Option<Arc<dyn EditableRecords>>,
        folder: tempfile::TempDir,
    ) -> Result<Self, Failure> {
        let database = match shape.writer_wait {
            WriterWait::Shipped => Database::connect(db.url()).await?,
            WriterWait::Short(wait) => Database::connect_with_busy_timeout(db.url(), wait).await?,
        };
        database.migrate(Timestamp::from_second(START)?).await?;
        std::fs::create_dir_all(folder.path().join("logs"))?;
        let keys = Arc::new(database.open_keys(&folder.path().join("keys")).await?);
        let seal = LogSeal::new(&keys, folder.path().join("logs").join("security-head.log"));
        let csrf = CsrfKey::from_bytes(keys.csrf_key().to_bytes());
        let storage = AuthStorage::new(database.clone(), Arc::clone(&keys), seal.clone());
        let clock = Arc::new(TestClock(AtomicI64::new(START)));
        let party = RelyingParty::from_public_url(PUBLIC_URL, "Bugaboo")?;
        let mailer = FakeMailer::default();
        let ai = FakeAiProvider::default();
        let services = AuthServices::new(
            storage.clone(),
            clock.clone(),
            PasswordHasher::new()?,
            match shape.passkeys {
                PasskeySupport::Available => Some(Passkeys::new(&party)?),
                PasskeySupport::Missing => None,
            },
            csrf,
            FailureLimits::with_tries_a_day(shape.tries.per_minute(), shape.tries.a_day()),
            "Bugaboo".to_owned(),
        )
        .with_mailer(Arc::new(mailer.clone()))
        .with_ai_provider(Arc::new(ai.clone()))
        .with_public_url(PUBLIC_URL);
        let files_folder = folder.path().join(bb_files::FILES_FOLDER);
        let (files, s3) = match shape.files {
            FilesIn::ThisComputer => (
                StoredFiles::on_disk(files_folder, PreviewCommand::in_process()),
                None,
            ),
            FilesIn::S3 => {
                let fake = bb_testing::s3::FakeS3::start().await?;
                let settings = bb_files::S3Settings {
                    address: fake.address().to_owned(),
                    bucket: bb_testing::s3::BUCKET.to_owned(),
                    region: "eu-central-1".to_owned(),
                    prefix: String::new(),
                    key_id: "made-up-key".to_owned(),
                    secret: zeroize::Zeroizing::new("made-up-secret".to_owned()),
                };
                let files =
                    StoredFiles::in_s3(files_folder, &settings, PreviewCommand::in_process())?;
                (files, Some(fake))
            }
        };
        let files = Arc::new(files);
        let services = services
            .with_files(Arc::clone(&files) as Arc<dyn bb_app::files::FileStore>)
            // Bugaboo's own client of the virus scanner, with a time limit a test can wait for:
            // the tests that switch the check on start a fake daemon (`bb_testing::clamd`).
            .with_scanner(Arc::new(bb_files::ClamdScanner::within(SCANNER_LIMIT)));
        // Backups go into the backups folder of the rig's own data folder (OPS-07).
        let data = crate::data_folder::DataFolder::existing(folder.path())
            .ok_or("the folder of the rig is gone")?;
        std::fs::create_dir_all(data.backups())?;
        let services = services.with_backups(Arc::new(crate::wiring::server_backups(
            database.clone(),
            data,
            keys,
            files,
        )));
        // The files of *Download my data*, in the folder the program prepares for them.
        let exports = folder.path().join(bb_files::EXPORTS_FOLDER);
        std::fs::create_dir_all(&exports)?;
        let services = services.with_exports(Arc::new(bb_files::DiskExports::new(exports)));
        let services = match records {
            Some(records) => services.with_records(records),
            None => services,
        };
        let services = Arc::new(services);
        // The first start, as the wiring does it.
        let code = if shape.first_start == FirstStart::Made {
            first_start(&services)
                .await
                .map_err(|error| error.to_string())?
        } else {
            None
        };
        Ok(Self {
            database,
            storage,
            services,
            clock,
            seal,
            mailer,
            ai,
            setup_code: code
                .map(|code| code.as_str().to_owned())
                .unwrap_or_default(),
            folder,
            s3,
        })
    }

    /// How many events the database holds: the outbox read from its start by a reader that never
    /// ran.
    pub(super) async fn event_count(&self) -> Result<usize, Failure> {
        let nobody = TechnicalName::new("never-reads")?;
        Ok(self.database.outbox_after(&nobody, 1_000_000).await?.len())
    }

    /// The moment on the clock of the test.
    pub(super) fn clock_now(&self) -> Timestamp {
        self.clock.now()
    }

    /// Sets a whole-number setting of the organization, the way the settings screen will.
    pub(super) async fn set_organization_setting(
        &self,
        key: &str,
        value: i64,
    ) -> Result<(), Failure> {
        self.put_setting(key, SettingValue::Integer(value)).await
    }

    /// Sets a yes-or-no setting of the organization.
    pub(super) async fn set_organization_switch(
        &self,
        key: &str,
        value: bool,
    ) -> Result<(), Failure> {
        self.put_setting(key, SettingValue::Bool(value)).await
    }

    /// Sets a text setting of the organization.
    pub(super) async fn set_organization_text(
        &self,
        key: &str,
        value: &str,
    ) -> Result<(), Failure> {
        self.put_setting(key, SettingValue::Text(value.to_owned()))
            .await
    }

    /// Enters the mail server and switches e-mail on: what the jobs that send mail need.
    pub(super) async fn turn_mail_on(&self) -> Result<(), Failure> {
        self.set_organization_text("mail.host", "mail.example.test")
            .await?;
        self.set_organization_text("mail.from", "bugaboo@example.test")
            .await?;
        self.set_organization_switch("mail.enabled", true).await
    }

    /// Switches AI apps and agents on for the organization, as an administrator does: both start
    /// off (COMP-04), and the tests of apps and agents need them.
    pub(super) async fn turn_ai_apps_and_agents_on(&self) -> Result<(), Failure> {
        for switch in [AI_APPS_ENABLED.definition(), AGENTS_ENABLED.definition()] {
            self.set_organization_switch(switch.key(), true).await?;
        }
        Ok(())
    }

    /// Runs the jobs that are due until none is left, as the job runner does; how many ran.
    pub(super) async fn run_jobs(&self) -> Result<usize, Failure> {
        let mut total = 0;
        loop {
            let taken = self
                .services
                .ctx(RequestInfo::default())
                .run_due_jobs()
                .await
                .map_err(|error| error.to_string())?;
            if taken == 0 {
                return Ok(total);
            }
            total += taken;
        }
    }

    async fn put_setting(&self, key: &str, value: SettingValue) -> Result<(), Failure> {
        let mut ids = SystemIds;
        let event = DomainEvent {
            id: EventId::generate(&mut ids)?,
            time: self.clock_now(),
            actor: Actor::System,
            channel: Channel::System,
            entity: EntityRef {
                kind: EntityKind::new("setting")?,
                id: EntityId::from_bytes(bb_auth::stable_id("setting", key))?,
            },
            changes: vec![],
            reason: None,
            run: None,
        };
        self.database
            .set_setting(
                &event,
                &SettingChange {
                    key: key.to_owned(),
                    scope: bb_core::settings::Scope::Organization,
                    value,
                    locked: false,
                },
            )
            .await?;
        Ok(())
    }

    /// The use cases as the HTTP layer sees them.
    pub(super) fn api(&self) -> &dyn AuthApi {
        &*self.services
    }

    /// A request from nowhere in particular.
    pub(super) fn info() -> RequestInfo {
        RequestInfo::default()
    }

    /// Creates the first administrator with the setup code.
    pub(super) async fn admin(&self, email: &str) -> Result<Started, AppError> {
        self.api()
            .complete_setup(
                Self::info(),
                CompleteSetup {
                    code: self.setup_code.clone(),
                    display_name: "Ada Admin".to_owned(),
                    email: email.to_owned(),
                    password: PASSWORD.to_owned(),
                    previous_session: None,
                },
            )
            .await
    }

    /// Creates a person with an invitation from the administrator behind `admin_session`.
    pub(super) async fn person(
        &self,
        admin_session: &str,
        email: &str,
    ) -> Result<Started, AppError> {
        self.person_called(admin_session, email, "Bob Builder")
            .await
    }

    /// The same, for a person who gives this name when they accept.
    pub(super) async fn person_called(
        &self,
        admin_session: &str,
        email: &str,
        display_name: &str,
    ) -> Result<Started, AppError> {
        let created = self
            .api()
            .create_invitation(
                Self::info(),
                CreateInvitation {
                    session_token: admin_session.to_owned(),
                    email: email.to_owned(),
                },
            )
            .await?
            .into_value();
        self.api()
            .accept_invitation(
                Self::info(),
                AcceptInvitation {
                    secret: secret_of(&created.link_path),
                    display_name: display_name.to_owned(),
                    password: PASSWORD.to_owned(),
                    previous_session: None,
                },
            )
            .await
    }

    /// Signs in with e-mail address and password.
    pub(super) async fn sign_in(&self, email: &str, password: &str) -> Result<Started, AppError> {
        self.api()
            .sign_in(
                Self::info(),
                SignIn {
                    email: email.to_owned(),
                    password: password.to_owned(),
                    previous_session: None,
                },
            )
            .await
    }

    /// What the person behind a session may do for the whole organization.
    pub(super) async fn permissions(&self, session: &str) -> Result<Vec<Permission>, Failure> {
        let me = self
            .api()
            .authenticate(
                Self::info(),
                AuthenticateQuery {
                    session_token: session.to_owned(),
                },
            )
            .await
            .map_err(|error| error.to_string())?;
        Ok(me.access.permissions().iter().copied().collect())
    }

    /// How many people can manage roles for the whole organization (setup is open while it is 0).
    pub(super) async fn role_managers(&self) -> Result<usize, Failure> {
        let state = self.storage.organization_state().await?;
        Ok(bb_app::access::guards::role_managers(&state).len())
    }

    /// The version a role has now, as the store holds it.
    pub(super) async fn role_version(&self, role: RoleId) -> Result<i64, Failure> {
        let found = self.storage.role(role).await?.ok_or("no such role")?;
        Ok(found.role.version)
    }

    /// The version a group has now, as the store holds it.
    pub(super) async fn group_version(&self, group: GroupId) -> Result<i64, Failure> {
        let found = self.storage.group(group).await?.ok_or("no such group")?;
        Ok(found.version)
    }

    /// The account with this address, if there is one.
    pub(super) async fn account_by_email(
        &self,
        email: &str,
    ) -> Result<Option<bb_app::auth::Account>, Failure> {
        Ok(self.storage.account_by_email(email).await?)
    }

    /// The person with this address.
    pub(super) async fn person_id(&self, email: &str) -> Result<UserId, Failure> {
        let account = self
            .storage
            .account_by_email(email)
            .await?
            .ok_or("no such person")?;
        Ok(account.person.id)
    }
}

/// The secret in the link of an invitation (after the `#`).
pub(super) fn secret_of(link_path: &str) -> String {
    link_path
        .split_once('#')
        .map(|(_, secret)| secret.to_owned())
        .unwrap_or_default()
}

/// A request from `address`, which the limits count by its network; a request of [`Rig::info`]
/// names none.
pub(super) fn from(address: &str) -> Result<RequestInfo, Failure> {
    Ok(RequestInfo {
        network: Some(bb_core::network::NetworkPrefix::from_address(
            address.parse()?,
        )),
        device: bb_auth::Device::default(),
        ..RequestInfo::default()
    })
}

/// The error code of a refused request, or `None` when it was not refused. A wait (429) or a
/// failure of the server is no refusal with a code and no success either: it fails the test, so
/// that `None` always means that the request went through.
pub(super) fn refused<T>(result: Result<T, AppError>) -> Option<ErrorCode> {
    let error = result.err()?;
    assert!(
        error.code().is_some(),
        "{error:?} is neither a success nor a refusal with a code"
    );
    error.code()
}

/// The same for a helper that boxed the error of the use case on the way out.
pub(super) fn refused_boxed<T>(result: Result<T, Failure>) -> Option<ErrorCode> {
    refused(result.map_err(|error| match error.downcast::<AppError>() {
        Ok(app) => *app,
        Err(other) => panic!("{other:?} is not a refusal of a use case"),
    }))
}
