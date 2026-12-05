//! Makes the organization: the first administrator with the setup code, everybody else as that
//! administrator, by invitation, through the use cases the API calls. Every change therefore has
//! its event and its security log entry, and nothing is written to the database by hand.
//!
//! The generator never reads the clock. Every date comes from the one start moment it is given:
//! the people join in the time before it, one every [`STEP_SECONDS`], and what follows the people
//! (groups, roles, projects, assignments) is made in the last [`LATER_SECONDS`], one change every
//! second, so no two changes have the same moment and the order of the records is the same every
//! time.

use std::fmt::{self, Write as _};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bb_app::access::{Authorized, Masked};
use bb_app::auth::{
    AcceptInvitation, AuthApi, AuthServices, CompleteSetup, ConfirmCodeApp, CreateAccessKey,
    CreateInvitation, CreatedInvitation, NoFailureLimit, RequestInfo, SecondStepStore as _,
    SignOut, StartCodeApp, Started, create_access_key,
};
use bb_app::context::Clock as _;
use bb_app::first_start::first_start;
use bb_app::settings::{ChangeSetting, SettingsScope, change_setting};
use bb_auth::{CsrfKey, PasswordHasher, TotpSecret};
use bb_core::access_key::KeyChoice;
use bb_core::data_folder::{BACKUPS_FOLDER, PRIVACY_FOLDER, REPLAY_LIST_FILE};
use bb_core::edit::{DraftTarget, EditWhat};
use bb_core::id::UserId;
use bb_core::message::{self, Message};
use bb_core::settings::{
    REGION_DATE_FORMAT, REGION_FIRST_DAY, REGION_NUMBER_FORMAT, REGION_TIME_ZONE, SettingValue,
};
use bb_files::{DiskExports, EXPORTS_FOLDER, FILES_FOLDER, PreviewCommand, StoredFiles};
use bb_store::backup::{BackupPlaces, FolderBackups, FolderOf};
use bb_store::{
    AuthStorage, DATABASE_FILE, Database, KEYS_FOLDER, KeyRing, LOGS_FOLDER, LogSeal,
    SECURITY_LOG_ANCHOR_FILE, Verification,
};
use jiff::Timestamp;

use crate::clock::SampleClock;
use crate::error::{SampleError, Step};
use crate::names::NameList;
use crate::password::random_password;
use crate::people_plan::{ACCESS_KEYS, SamplePerson, sample_people};
use crate::privacy_work::Gone;

/// The seed of the sample when nobody names another one.
pub const DEFAULT_SEED: u64 = 42;

/// Seconds between two people joining. Short enough that the administrator's session never runs
/// out of idle time while the sample is made (30 minutes by default).
pub const STEP_SECONDS: i64 = 20;

/// The place of the administrator who makes the organization: the first person, made with the setup
/// code.
pub(crate) const ADMINISTRATOR: usize = 0;

/// Seconds reserved before the start moment for what follows the people: one change every second.
/// The sample is made in less than this; its end is always before the start moment.
pub const LATER_SECONDS: i64 = 3600;

/// What the sample is made from.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Decides the people and their order.
    pub seed: u64,
    /// The moment the sample ends. Everything is dated before it.
    pub start: Timestamp,
}

/// Where the database is.
#[derive(Clone, Debug)]
pub enum Target {
    /// The built-in database: a file in the data folder.
    BuiltIn,
    /// An empty database at an address (`postgres://…`, or `sqlite:…` for a file elsewhere). The
    /// address can hold a password, so it never shows in a message.
    Address(String),
}

/// A person that was made, with the ways to sign in as them.
pub struct MadePerson {
    /// The plan the person was made from.
    pub person: SamplePerson,
    /// The ID the database gave the person (random by design).
    pub id: UserId,
    /// The random password of this run.
    pub password: String,
    /// The secret of the code app, for people who have one (base 32, as an app takes it).
    pub code_app_secret: Option<String>,
    /// The access key, for people who have one (the whole key, `bb_…`).
    pub access_key: Option<String>,
}

// Passwords and secrets never show in a message or a failed test.
impl fmt::Debug for MadePerson {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MadePerson")
            .field("person", &self.id)
            .finish_non_exhaustive()
    }
}

/// What a step after the people can use: the use cases, signed in as the first administrator.
pub struct World<'a> {
    /// The use cases: signing in, inviting, groups, roles, projects, settings.
    pub services: &'a AuthServices<AuthStorage>,
    /// The storage the use cases write to, to look up what they made by its name.
    pub storage: &'a AuthStorage,
    /// The session of the administrator who makes the organization (the secret of its cookie).
    pub administrator_session: &'a str,
    /// The people, in the order they were made.
    pub people: &'a [MadePerson],
    /// The clock of the sample; [`World::tick`] moves it on a second before each change.
    pub clock: &'a SampleClock,
    /// The moment the sample ends (`--start`): what comes after the people ends before it.
    pub start: Timestamp,
    /// The seed the sample is made from.
    pub seed: u64,
}

impl World<'_> {
    /// A request from the server's own computer, as the sample makes every change.
    #[must_use]
    pub fn request(&self) -> RequestInfo {
        request()
    }

    /// What a server does after changes, once at the end of the sample: the history of every issue,
    /// the index of the text search and the notifications are read from the events (the jobs
    /// `history.catch-up`, `text-index.catch-up` and every round of the job runner), so the first
    /// page that shows them does not have to. Reading every event of the working hours first took
    /// seconds on a computer at work and timed out under load.
    ///
    /// # Errors
    /// The step that failed.
    pub async fn catch_up(&self) -> Result<(), SampleError> {
        let ctx = self.services.ctx(self.request());
        ctx.catch_up_history()
            .await
            .map_err(|error| SampleError::step(Step::History, &error))?;
        ctx.catch_up_text_index()
            .await
            .map_err(|error| SampleError::step(Step::TextIndex, &error))?;
        ctx.catch_up_notifications()
            .await
            .map_err(|error| SampleError::step(Step::Notifications, &error))?;
        Ok(())
    }

    /// Moves the clock on by a second, so the next change has a moment of its own.
    pub fn tick(&self) {
        self.clock.advance(1);
    }

    /// Sets the clock to a moment, in seconds since 1970: the one place the stages of the sample
    /// move the clock to a moment of their own.
    ///
    /// # Errors
    /// [`SampleError::Start`] for a moment that no clock can show.
    pub fn move_clock_to(&self, moment: i64) -> Result<(), SampleError> {
        self.clock
            .set(Timestamp::from_second(moment).map_err(|_| SampleError::Start(moment))?);
        Ok(())
    }
}

/// The extension point: what comes after the people. [`crate::Organization`] fills it in with the
/// groups, the roles of the plan of the people, the projects and the assignments, made through the use cases
/// of the policy engine, the projects and the roles. [`NothingMore`] stands in where only the
/// people are wanted. A step runs once, after every person exists and before the administrator
/// signs out.
pub trait Later {
    /// How long before the organization the people join, in seconds: the time that what follows
    /// the people has to work in. None by default, so the people join in the hours before `start`.
    fn history_seconds(&self) -> i64 {
        0
    }

    /// What the step left behind that the dump looks for again.
    fn left_behind(&self) -> LeftBehind {
        LeftBehind::default()
    }

    /// Makes whatever follows the people.
    fn after_people(&mut self, world: &World<'_>) -> impl Future<Output = Result<(), SampleError>>;
}

/// What the sample made that the dump looks for again to say it is there: how many issues it was
/// asked to make, and the locks and drafts it left behind.
#[derive(Clone, Debug, Default)]
pub struct LeftBehind {
    /// How many issues the sample was asked to make.
    pub issues: u32,
    /// The texts somebody is editing.
    pub locks: Vec<EditWhat>,
    /// The drafts waiting: who wrote them and what they are for.
    pub drafts: Vec<(UserId, DraftTarget)>,
    /// The moment the people began to work together (reports, status changes under workflows,
    /// files, following): the dump counts what they did from here.
    pub work_since: Option<Timestamp>,
    /// The keys of the agents the sample made, for `sign-in.txt`.
    pub agent_keys: Vec<AgentKey>,
    /// How many of the issues handed over to agents the person of the agent may not change.
    pub agent_work_unchangeable: u64,
    /// The people who left (part 8): they cannot sign in, so `sign-in.txt` leaves them out.
    pub gone: Option<Gone>,
}

/// The key of an agent, and whom it works for. It goes to `sign-in.txt` and nowhere else.
#[derive(Clone)]
pub struct AgentKey {
    /// What its line of `sign-in.txt` starts with (`agentKeyMark` of the plan).
    pub mark: String,
    /// The name of the agent.
    pub agent: String,
    /// The e-mail address of the person the agent works for.
    pub email: String,
    /// The whole key (`bb_…`).
    pub key: String,
}

// A key never shows in a message or a failed test.
impl fmt::Debug for AgentKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AgentKey")
            .field("agent", &self.agent)
            .finish_non_exhaustive()
    }
}

/// The step that follows the people today: none.
#[derive(Clone, Copy, Debug, Default)]
pub struct NothingMore;

impl Later for NothingMore {
    async fn after_people(&mut self, _world: &World<'_>) -> Result<(), SampleError> {
        Ok(())
    }
}

/// A finished sample: its people and the open database, to dump and check.
pub struct Sample {
    pub(crate) options: Options,
    pub(crate) people: Vec<MadePerson>,
    pub(crate) database: Database,
    pub(crate) storage: AuthStorage,
    pub(crate) seal: LogSeal,
    pub(crate) left_behind: LeftBehind,
    /// The data folder, which holds the files and the backups.
    pub(crate) data_folder: PathBuf,
}

impl Sample {
    /// The folder the backups of the sample are in.
    pub(crate) fn backups_folder(&self) -> PathBuf {
        self.data_folder.join(BACKUPS_FOLDER)
    }

    /// The people, in the order they were made.
    #[must_use]
    pub fn people(&self) -> &[MadePerson] {
        &self.people
    }

    /// Checks the whole security log, as `bugaboo security-log verify` does.
    ///
    /// # Errors
    /// [`SampleError::LogBroken`] when an entry does not verify, and the errors of the database.
    pub async fn verify_security_log(&self) -> Result<u64, SampleError> {
        match self.database.verify_security_log(&self.seal).await? {
            Verification::Valid {
                entries, anchored, ..
            } if anchored || entries == 0 => Ok(entries),
            Verification::Valid { .. } => Err(SampleError::LogNotAnchored),
            Verification::Broken { seq, reason } => Err(SampleError::LogBroken {
                seq,
                reason: format!("{reason:?}"),
            }),
        }
    }

    /// The ways to sign in, as the text of `sign-in.txt`: the only place where passwords and
    /// secrets are written.
    #[must_use]
    pub fn sign_in_text(&self) -> String {
        let mut text = String::new();
        for line in Message::from(message::SAMPLE_SIGN_IN_HEADER)
            .render()
            .lines()
        {
            text.push_str("# ");
            text.push_str(line);
            text.push('\n');
        }
        let gone = self.left_behind.gone;
        for made in self
            .people
            .iter()
            .filter(|made| !gone.is_some_and(|gone| gone.left(made.id)))
        {
            text.push_str(&made.person.email);
            text.push('\t');
            text.push_str(&made.password);
            text.push('\t');
            text.push_str(made.person.role.code());
            text.push('\t');
            text.push_str(&made.person.name);
            // The secret of the code app (empty for most), then the access key.
            if made.code_app_secret.is_some() || made.access_key.is_some() {
                text.push('\t');
                text.push_str(made.code_app_secret.as_deref().unwrap_or_default());
            }
            if let Some(key) = &made.access_key {
                text.push('\t');
                text.push_str(key);
            }
            text.push('\n');
        }
        // The keys of the agents follow as comment lines, so a reader of the people skips them.
        for agent in &self.left_behind.agent_keys {
            let _ = writeln!(
                text,
                "{}\t{}\t{}\t{}",
                agent.mark, agent.agent, agent.email, agent.key
            );
        }
        text
    }

    /// Makes the statistics SQLite chooses its indexes by from every row
    /// (`Database::refresh_statistics`): the tables were empty when the migrations analysed them,
    /// and the first searches on the new data are then planned as on a database that grew slowly.
    ///
    /// # Errors
    /// Fails when the database cannot make its statistics.
    pub async fn refresh_statistics(&self) -> Result<(), SampleError> {
        self.database.refresh_statistics().await?;
        Ok(())
    }

    /// Closes the database, so its file holds everything and can be copied.
    pub async fn close(self) {
        self.database.close().await;
    }
}

/// The address a person invited by `link_path` opens: the secret is after the `#`.
fn secret_of(link_path: &str) -> &str {
    link_path.split_once('#').map_or("", |(_, secret)| secret)
}

/// A request from nowhere in particular: the sample is made on the server's own computer.
fn request() -> RequestInfo {
    RequestInfo::default()
}

/// Makes the organization of `options` in `data_folder` (made when missing) on `target`.
///
/// # Errors
/// [`SampleError`] for a folder or database that fails and for a use case that refuses a step.
pub async fn create<L: Later>(
    options: &Options,
    data_folder: &Path,
    target: &Target,
    later: &mut L,
) -> Result<Sample, SampleError> {
    let plan = sample_people(options.seed, &NameList::bundled()?)?;
    let count = i64::try_from(plan.len()).unwrap_or(0);
    let first_moment = moment(
        options.start,
        -(count * STEP_SECONDS + LATER_SECONDS + later.history_seconds()),
    )?;
    let clock = Arc::new(SampleClock::at(first_moment, options.seed));

    let Opened {
        database,
        storage,
        seal,
        csrf,
        keys,
    } = open(data_folder, target, first_moment).await?;
    let services = AuthServices::new(
        storage.clone(),
        clock.clone(),
        PasswordHasher::new().map_err(|error| SampleError::step(Step::PasswordHasher, &error))?,
        // Passkeys come later (AUTH-08, PRIV-04 and the sample of M3 on).
        None,
        csrf,
        Arc::new(NoFailureLimit),
        Message::from(message::APP_NAME).render(),
    )
    // An address of its own under the domain of its people: the server that opens the sample
    // later is started with the address people reach it at.
    .with_public_url(format!("https://{}", crate::people_plan::EMAIL_DOMAIN));
    let services = with_folders(services, data_folder, &database, keys);
    let api: &dyn AuthApi = &services;

    let mut made: Vec<MadePerson> = Vec::with_capacity(plan.len());
    let mut administrator_session = String::new();
    for (at, person) in plan.into_iter().enumerate() {
        let index = i64::try_from(at).unwrap_or(0);
        clock.set(moment(first_moment, index * STEP_SECONDS)?);
        let password = random_password()?;
        let started = if at == 0 {
            first_administrator(&services, &person, &password).await?
        } else {
            invited(api, &administrator_session, &person, &password).await?
        };
        let code_app_secret = if person.code_app {
            Some(
                add_code_app(
                    api,
                    &storage,
                    &clock,
                    &started.session_token,
                    started.person.id,
                    &password,
                )
                .await?,
            )
        } else {
            None
        };
        // What the person chose for themselves, and the first keys of the few who have one. They
        // run out long before the sample ends; the keys of `sign-in.txt` are made again at its end.
        choose_region(&services, &started.session_token, &person).await?;
        if let Some((name, choice)) = person.access_key.and_then(|at| ACCESS_KEYS.get(at)) {
            add_access_key(&services, &started.session_token, &password, name, *choice).await?;
        }
        if at == 0 {
            // The administrator stays signed in to make everybody else.
            administrator_session.clone_from(&started.session_token);
        } else {
            sign_out(api, started.session_token).await?;
        }
        made.push(MadePerson {
            person,
            id: started.person.id,
            password,
            code_app_secret,
            access_key: None,
        });
    }

    clock.set(moment(first_moment, count * STEP_SECONDS)?);
    let world = World {
        services: &services,
        storage: &storage,
        administrator_session: &administrator_session,
        people: &made,
        clock: &clock,
        start: options.start,
        seed: options.seed,
    };
    later.after_people(&world).await?;
    // What a server reads from the events, once the history is made; then the keys of
    // `sign-in.txt`, and what their making added.
    world.catch_up().await?;
    let keys = keys_at_the_end(&world).await?;
    world.catch_up().await?;
    for (at, key) in keys {
        if let Some(person) = made.get_mut(at) {
            person.access_key = Some(key);
        }
    }
    sign_out(api, administrator_session).await?;

    Ok(Sample {
        data_folder: data_folder.to_path_buf(),
        left_behind: later.left_behind(),
        options: *options,
        people: made,
        database,
        storage,
        seal,
    })
}

/// Creates the first administrator with the setup code.
async fn first_administrator(
    services: &AuthServices<AuthStorage>,
    person: &SamplePerson,
    password: &str,
) -> Result<Started, SampleError> {
    // The first start, as the server does it: the roles first, so whoever sets the
    // organization up gets the Administrator role.
    let code = first_start(services)
        .await
        .map_err(|error| SampleError::step(Step::FirstStart, &error))?
        .ok_or(SampleError::SetupClosed)?;
    let api: &dyn AuthApi = services;
    api.complete_setup(
        request(),
        CompleteSetup {
            code: code.as_str().to_owned(),
            display_name: person.name.clone(),
            email: person.email.clone(),
            password: password.to_owned(),
            previous_session: None,
        },
    )
    .await
    .map_err(|error| SampleError::step(Step::FirstAdministrator, &error))
}

/// Creates a person as the administrator does: an invitation, and the person accepting it.
async fn invited(
    api: &dyn AuthApi,
    administrator_session: &str,
    person: &SamplePerson,
    password: &str,
) -> Result<Started, SampleError> {
    let created = api
        .create_invitation(
            request(),
            CreateInvitation {
                session_token: administrator_session.to_owned(),
                email: person.email.clone(),
            },
        )
        .await
        .map_err(|error| SampleError::step(Step::Invitation, &error))?;
    api.accept_invitation(
        request(),
        AcceptInvitation {
            secret: secret_of(&link_path(created)?).to_owned(),
            display_name: person.name.clone(),
            password: password.to_owned(),
            previous_session: None,
        },
    )
    .await
    .map_err(|error| SampleError::step(Step::AcceptingInvitation, &error))
}

/// The path of the invitation link, read from the answer the way the browser gets it.
fn link_path(created: Authorized<CreatedInvitation>) -> Result<String, SampleError> {
    plain_text(created, |created| created.link_path).ok_or(SampleError::LinkMissing)
}

/// One text out of an answer, read the way the browser gets it: through the answer's own view.
pub(crate) fn plain_text<T>(
    answer: Authorized<T>,
    pick: impl FnOnce(T) -> String,
) -> Option<String> {
    /// The one field of the answer the sample needs.
    #[derive(serde::Serialize)]
    struct Text {
        text: String,
    }
    impl Masked for Text {}
    answer
        .map(|answer| Text { text: pick(answer) })
        .masked_value()
        .ok()
        .and_then(|value| {
            value
                .get("text")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        })
}

/// Chooses the time zone, the way dates and numbers are written and the first day of the week, as
/// the person does in *My settings › Region*.
async fn choose_region(
    services: &AuthServices<AuthStorage>,
    session: &str,
    person: &SamplePerson,
) -> Result<(), SampleError> {
    let region = &person.region;
    let choices = [
        (REGION_TIME_ZONE.definition().key(), &region.time_zone),
        (REGION_DATE_FORMAT.definition().key(), &region.date_format),
        (
            REGION_NUMBER_FORMAT.definition().key(),
            &region.number_format,
        ),
        (REGION_FIRST_DAY.definition().key(), &region.first_day),
    ];
    for (key, value) in choices {
        change_setting(
            &services.ctx(request()),
            ChangeSetting {
                version: None,
                session_token: session.to_owned(),
                scope: SettingsScope::Person,
                key: key.to_owned(),
                value: SettingValue::Text(value.clone()),
            },
        )
        .await
        .map_err(|error| SampleError::step(Step::Region, &error))?;
    }
    Ok(())
}

/// The access keys of the few people who have one, made again at the end of the sample, so the keys
/// that `sign-in.txt` lists work from its end for as long as a new key does. The keys made with the
/// people, at the start of the sample's history, ran out long before the sample ended; they stay, as
/// a person's old keys do, and the random draws of everything between keep their order.
async fn keys_at_the_end(world: &World<'_>) -> Result<Vec<(usize, String)>, SampleError> {
    let mut keys = Vec::new();
    for (at, made) in world.people.iter().enumerate() {
        let Some((name, choice)) = made.person.access_key.and_then(|key| ACCESS_KEYS.get(key))
        else {
            continue;
        };
        let session = world.session_of(at).await?;
        world.tick();
        let key = add_access_key(world.services, &session, &made.password, name, *choice).await?;
        sign_out(world.services, session).await?;
        keys.push((at, key));
    }
    Ok(keys)
}

/// Creates an access key as the person does (the password is asked again) and returns the key.
async fn add_access_key(
    services: &AuthServices<AuthStorage>,
    session: &str,
    password: &str,
    name: &str,
    choice: KeyChoice,
) -> Result<String, SampleError> {
    let made = create_access_key(
        &services.ctx(request()),
        CreateAccessKey {
            session_token: session.to_owned(),
            password: password.to_owned(),
            name: name.to_owned(),
            choice,
            permissions: Vec::new(),
            projects: Vec::new(),
            expires_at: None,
            agent: None,
            renews: None,
        },
    )
    .await
    .map_err(|error| SampleError::step(Step::AccessKey, &error))?;
    plain_text(made, |made| made.secret).ok_or(SampleError::KeyMissing)
}

/// Ends the session, so nobody of the sample is signed in when it is done.
async fn sign_out(api: &dyn AuthApi, session_token: String) -> Result<(), SampleError> {
    api.sign_out(request(), SignOut { session_token })
        .await
        .map(|_| ())
        .map_err(|error| SampleError::step(Step::SigningOut, &error))
}

/// A moment `seconds` after (or, negative, before) `from`.
fn moment(from: Timestamp, seconds: i64) -> Result<Timestamp, SampleError> {
    Timestamp::from_second(from.as_second().saturating_add(seconds))
        .map_err(|error| SampleError::step(Step::Dates, &error))
}

/// The database with what the use cases need around it.
struct Opened {
    database: Database,
    storage: AuthStorage,
    seal: LogSeal,
    csrf: CsrfKey,
    keys: Arc<KeyRing>,
}

/// The backups of the sample, in the backups folder of its data folder, as a server makes them.
fn backups(
    data_folder: &Path,
    database: &Database,
    keys: Arc<KeyRing>,
    files: Arc<StoredFiles>,
) -> FolderBackups {
    let folder = data_folder.join(BACKUPS_FOLDER);
    let places = BackupPlaces {
        folder: folder.clone(),
        files,
        replay_list: data_folder.join(PRIVACY_FOLDER).join(REPLAY_LIST_FILE),
        // Only a restore writes the replay list; the sample makes backups and restores none.
        write_replay_list: Arc::new(|path: &Path, bytes: &[u8]| {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(path, bytes)
        }),
        keys,
    };
    let folder_of: FolderOf = Arc::new(move |_| Ok(folder.clone()));
    FolderBackups::new(database.clone(), places, folder_of)
}

/// The services with the folders of `data_folder` a server keeps its files in.
fn with_folders(
    services: AuthServices<AuthStorage>,
    data_folder: &Path,
    database: &Database,
    keys: Arc<KeyRing>,
) -> AuthServices<AuthStorage> {
    // The files of the sample and their previews are made in this process: nobody attacks it, and
    // the program that would be the child is not this one.
    let files = Arc::new(StoredFiles::on_disk(
        data_folder.join(FILES_FOLDER),
        PreviewCommand::in_process(),
    ));
    services
        .with_files(Arc::clone(&files) as Arc<dyn bb_app::files::FileStore>)
        // The files of *Download my data* and the backups of part 8, where a server keeps them.
        .with_exports(Arc::new(DiskExports::new(data_folder.join(EXPORTS_FOLDER))))
        .with_backups(Arc::new(backups(data_folder, database, keys, files)))
}

/// Opens (and migrates) the database and the keys in `data_folder`.
async fn open(
    data_folder: &Path,
    target: &Target,
    applied_at: Timestamp,
) -> Result<Opened, SampleError> {
    let keys_folder = data_folder.join(KEYS_FOLDER);
    let logs_folder = data_folder.join(LOGS_FOLDER);
    let made = [
        data_folder.to_path_buf(),
        keys_folder.clone(),
        logs_folder.clone(),
        data_folder.join(EXPORTS_FOLDER),
        data_folder.join(BACKUPS_FOLDER),
    ];
    for folder in &made {
        std::fs::create_dir_all(folder).map_err(|error| SampleError::folder(folder, &error))?;
    }
    let database = match target {
        Target::BuiltIn => Database::connect_file(&data_folder.join(DATABASE_FILE)).await?,
        Target::Address(url) => Database::connect(url).await?,
    };
    database.migrate(applied_at).await?;
    let keys = Arc::new(database.open_keys(&keys_folder).await?);
    let seal = LogSeal::new(&keys, logs_folder.join(SECURITY_LOG_ANCHOR_FILE));
    let csrf = CsrfKey::from_bytes(keys.csrf_key().to_bytes());
    let storage = AuthStorage::new(database.clone(), Arc::clone(&keys), seal.clone());
    Ok(Opened {
        database,
        storage,
        seal,
        csrf,
        keys,
    })
}

/// Sets up the code app of a person as the person would, and returns its secret.
async fn add_code_app(
    api: &dyn AuthApi,
    storage: &AuthStorage,
    clock: &SampleClock,
    session: &str,
    person: UserId,
    password: &str,
) -> Result<String, SampleError> {
    let step = Step::CodeApp;
    let setup = api
        .start_code_app(
            request(),
            StartCodeApp {
                session_token: session.to_owned(),
                password: password.to_owned(),
            },
        )
        .await
        .map_err(|error| SampleError::step(step, &error))?;
    // The app and the server share the secret; the sample reads it back to be the app.
    let stored = storage
        .totp_secret(person)
        .await?
        .ok_or(SampleError::SecretNotStored)?;
    let code = TotpSecret::from_bytes(&stored)
        .code_at(clock.now())
        .map_err(|error| SampleError::step(step, &error))?;
    api.confirm_code_app(
        request(),
        ConfirmCodeApp {
            session_token: session.to_owned(),
            code,
            password: password.to_owned(),
        },
    )
    .await
    .map_err(|error| SampleError::step(step, &error))?;
    Ok(setup.secret)
}
