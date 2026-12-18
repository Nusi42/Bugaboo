//! Wires the adapters to the use cases (architecture §4): opens the database, brings its schema up
//! to date, opens the key files, and builds the sign-in services around them. This is the only
//! place that knows both `bb-store` and `bb-app`.
//!
//! The order matters. The database is opened and brought up to date first, with the keys opened
//! with it (`Database::open_keys` refuses to make new keys for a database that already holds
//! secrets or a security log): a new database gets its keys after its tables, an older one before
//! its migrations, because the backup made before an upgrade is sealed with them
//! (`crate::upgrade`). Then the services are built, and last the setup code of the first start is
//! made, so a failure of any step stops the server before it listens.

use crate::replay_list::ReplayListOnDisk;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::anyhow;
use bb_ai::HttpAiProvider;
use bb_api::tls::ServedCertificate;
use bb_api::{AuthHandle, FailureLimits, ProbeHandle};
use bb_app::auth::{AuthServices, RequestInfo};
use bb_app::backups::{KeysDone, backup_form_of, record_keys_done};
use bb_app::context::{SystemClock, SystemIds};
use bb_app::first_start::first_start;
use bb_app::ports::SetupCodeFile;
use bb_auth::{CsrfKey, Passkeys, PasswordHasher, RelyingParty};
use bb_core::message::{self, Message};
use bb_files::StoredFiles;

use crate::file_storage::server_store;
use bb_notify::SmtpMailer;
use bb_store::{AuthStorage, Database, LogSeal};

use bb_store::backup::{FolderBackups, FolderOf, RuntimePause, WriteForm};

use crate::backup_form;
use crate::cli::backup::{folder_of_the_settings, places, record_made};
use crate::config::{Settings, TlsMode};
use crate::data_folder::{DataFolder, protect_key_files};
use crate::probe::{HostPaths, Probe, database_kind};
use crate::upgrade::{UpToDate, bring_up_to_date};
use bb_core::backup::run::BackupMaker;

/// The subcommand of the program that creates a preview, which the server starts as a child
/// process (ADR-0032 §4).
pub(crate) const PREVIEW_COMMAND: &str = "preview";

/// What the caller of `wire` knows and the status page shows.
#[derive(Default)]
pub(crate) struct Serving {
    /// The certificate the server serves (and keeps current), when it speaks HTTPS itself.
    pub(crate) certificate: Option<Arc<ServedCertificate>>,
}

/// What the server needs from the wiring.
pub(crate) struct Wired {
    /// The sign-in use cases for the API.
    pub(crate) auth: AuthHandle,
    /// How the status page and `/health/ready` measure the server.
    pub(crate) probe: ProbeHandle,
    /// The MCP server for outside AI apps (AI-20).
    pub(crate) mcp: bb_mcp::McpService,
    /// The setup code of the first start, to print once. `None` when an administrator exists.
    pub(crate) setup_code: Option<String>,
    /// The services the background job worker runs with (`bb-jobs`).
    pub(crate) jobs: Arc<AuthServices<AuthStorage>>,
    /// The hold of this server on its database, which a restore needs alone (ADR-0046).
    pub(crate) server_hold: bb_store::ServerHold,
}

/// The setup code file of a server without a console, as the use case that makes the first
/// administrator sees it: something it can remove.
struct SetupCodeOnDisk(PathBuf);

impl SetupCodeFile for SetupCodeOnDisk {
    fn remove(&self) -> std::io::Result<()> {
        match std::fs::remove_file(&self.0) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

/// The program, its settings file and the private key of a certificate of the operator's own:
/// the files besides the data folder whose rights the start and the status page look at.
pub(crate) fn host_paths(settings: &Settings) -> HostPaths {
    HostPaths {
        program: std::env::current_exe().unwrap_or_default(),
        config: settings.config_file.clone(),
        tls_key: match &settings.tls {
            TlsMode::Files { key, .. } => Some(key.clone()),
            TlsMode::SelfSigned | TlsMode::Off => None,
        },
    }
}

/// The file of the certificate the server created itself, when it speaks HTTPS with one: the one
/// the administrators may download for the computers of AI apps.
fn own_certificate(settings: &Settings, data: &DataFolder) -> Option<PathBuf> {
    (settings.tls == TlsMode::SelfSigned).then(|| bb_api::tls::certificate_path(&data.tls()))
}

/// Whether the database of these settings is a PostgreSQL server reached over the network
/// without a checked certificate.
pub(crate) fn certificate_unchecked(settings: &Settings) -> bool {
    settings
        .database_url
        .as_deref()
        .is_some_and(bb_store::certificate_unchecked)
}

pub(crate) fn database_failed(error: &impl std::fmt::Display) -> anyhow::Error {
    anyhow!(message::server_database_failed(error).render())
}

/// The backup files of the running server (OPS-07): created into the folder the setting names,
/// or the backups folder of the data folder.
pub(crate) fn server_backups(
    database: Database,
    data: DataFolder,
    keys: Arc<bb_store::KeyRing>,
    files: Arc<StoredFiles>,
) -> FolderBackups {
    // The folder and the form of each backup come with it, from the settings.
    let places = places(&data, data.backups(), keys, files);
    let data = Arc::new(data);
    let write_form: WriteForm = {
        let data = Arc::clone(&data);
        Arc::new(move |form| backup_form::remember(&data, form))
    };
    let folder_of: FolderOf = Arc::new(move |named| {
        folder_of_the_settings(&data, named)
            .map_err(|error| std::io::Error::other(error.to_string()))
    });
    FolderBackups::new(database, places, folder_of, write_form).judging_elsewhere(Arc::new(
        |folder| crate::system::on_another_computer(std::path::Path::new(folder)),
    ))
}

/// The stored data of an installation that exists, opened by the commands that look after it
/// (`security-log verify`, `rotate-key`, `keys export`) and not by the server.
pub(crate) struct Store {
    pub(crate) database: Database,
    pub(crate) keys: Arc<bb_store::KeyRing>,
    pub(crate) seal: LogSeal,
}

/// What a start settles once the database is up to date and the keys are open: the exports a `keys
/// import` left to forget, and the file of the data folder that says whether backups are encrypted,
/// now that the settings can be read (the next backup without them knows what they say).
async fn settle_keys_and_backups(
    storage: &AuthStorage,
    keys: &bb_store::KeyRing,
    data: &DataFolder,
) -> anyhow::Result<()> {
    // The server starts either way: the mark stays for the next start when this one fails.
    if let Some(warning) = ImportMark::warning(&forget_imported_exports(storage, keys, data).await)
    {
        tracing::warn!("{warning}");
    }
    backup_form::follow_the_settings(data, backup_form_of(storage).await?);
    Ok(())
}

/// A check of a master key file, as the mark of `keys import` holds it
/// ([`DataFolder::exports_to_forget`], [`import_mark`]), so a start knows whether the import stopped
/// before it placed its file. One-way, and only the same file gives the same check.
pub(crate) fn master_key_check(master_key_file: &[u8]) -> String {
    use sha2::{Digest as _, Sha256};
    bb_core::hex::encode(
        &Sha256::new()
            .chain_update(MARK_TEXT)
            .chain_update(master_key_file)
            .finalize(),
    )
}

/// The mark of `keys import`: the check of the master key file it replaces (empty when there was
/// none) and of the one it puts in place, one per line.
pub(crate) fn import_mark(replaced: Option<&[u8]>, incoming: &[u8]) -> String {
    format!(
        "{}\n{}\n",
        replaced.map(master_key_check).unwrap_or_default(),
        master_key_check(incoming)
    )
}

/// The check of the replaced master key file that the mark names, when it can be read as a mark
/// and names one.
fn replaced_by(mark: &[u8]) -> Option<&str> {
    let mut lines = std::str::from_utf8(mark).ok()?.lines();
    let (replaced, _incoming) = (lines.next()?, lines.next()?);
    (lines.next().is_none() && !replaced.is_empty()).then_some(replaced)
}

/// What the check of the mark hashes before the master key file.
const MARK_TEXT: &[u8] = b"bugaboo keys import mark\0";

/// What became of the mark of `keys import` ([`DataFolder::exports_to_forget`]).
pub(crate) enum ImportMark {
    /// There was none.
    None,
    /// The exports are forgotten, and the mark is gone.
    Forgotten,
    /// The import stopped before its master key was placed: the exports stand, and the mark is
    /// gone.
    NotPlaced,
}

impl ImportMark {
    /// What a person is told about it, if anything: on the command line or in the log of a start.
    pub(crate) fn warning(found: &anyhow::Result<Self>) -> Option<String> {
        match found {
            Ok(Self::None | Self::Forgotten) => None,
            Ok(Self::NotPlaced) => Some(Message::from(message::KEYS_IMPORT_NOT_PLACED).render()),
            Err(error) => {
                Some(message::keys_import_exports_not_forgotten(format!("{error:#}")).render())
            }
        }
    }
}

/// Forgets the exports of the master keys when `keys import` put another master key in place and
/// the database has not forgotten them yet ([`DataFolder::exports_to_forget`]): the new key was not
/// exported from here, whatever its ID. The change has its event and its line in the security log,
/// signed with the keys now in place; then the mark goes. When the master key file in place is the
/// one the import replaced, it stopped before it placed its own: the exports stand, and the mark
/// goes. A database from before the exports were remembered has none to forget.
///
/// # Errors
/// When the database, the mark or the master key file fails; the mark stays, for the next try.
pub(crate) async fn forget_imported_exports(
    storage: &AuthStorage,
    keys: &bb_store::KeyRing,
    data: &DataFolder,
) -> anyhow::Result<ImportMark> {
    let mark = data.exports_to_forget();
    let named = match std::fs::read(&mark) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(ImportMark::None),
        named => named?,
    };
    let in_place = std::fs::read(data.keys().join(bb_store::MASTER_KEY_FILE))?;
    // Only the file the import replaced, still in place, says it stopped before its key was
    // placed; anything else (its key, a key rotated or dropped since, a mark that cannot be read)
    // forgets the exports, the safe way.
    let placed = replaced_by(&named) != Some(master_key_check(&in_place).as_str());
    if placed && storage.database().asks_about_encryption().await? {
        record_keys_done(
            storage,
            &mut SystemIds,
            KeysDone::Imported(&keys.ids()?),
            jiff::Timestamp::now(),
        )
        .await
        .map_err(|error| anyhow!("{error}"))?;
    }
    match std::fs::remove_file(&mark) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    Ok(if placed {
        ImportMark::Forgotten
    } else {
        ImportMark::NotPlaced
    })
}

/// Opens the database and the keys of an installation that exists. It changes nothing: no
/// migration, and no new keys for a database that has data (`Database::open_keys`).
///
/// # Errors
/// Fails with a plain explanation when the database cannot be opened or the key files are
/// missing.
pub(crate) async fn open_store(settings: &Settings, data: &DataFolder) -> anyhow::Result<Store> {
    let database = connect(settings, data).await?;
    let keys = Arc::new(
        database
            .open_keys(&data.keys())
            .await
            .map_err(|error| database_failed(&error))?,
    );
    let seal = LogSeal::new(&keys, data.security_log_anchor());
    Ok(Store {
        database,
        keys,
        seal,
    })
}

/// Opens the database the settings name: the address given, or the built-in database of the
/// data folder. Nothing is migrated.
pub(crate) async fn connect(settings: &Settings, data: &DataFolder) -> anyhow::Result<Database> {
    match &settings.database_url {
        Some(url) => Database::connect(url).await,
        None => Database::connect_file(&data.database_file()).await,
    }
    .map_err(|error| database_failed(&error))
}

/// The database of a running server, with the hold the server keeps on it while it runs, so a
/// restore from another computer refuses (ADR-0046).
async fn connect_as_server(
    settings: &Settings,
    data: &DataFolder,
) -> anyhow::Result<(Database, bb_store::ServerHold)> {
    let database = connect(settings, data).await?;
    let hold = database
        .hold_as_server()
        .await
        .map_err(|error| database_failed(&error))?;
    Ok((database, hold))
}

/// Opens everything the sign-in routes need.
///
/// # Errors
/// Fails with a plain explanation when the database cannot be opened or migrated, when the key
/// files are missing from a database that needs them, or when the system gives no secure
/// randomness.
pub(crate) async fn wire(
    settings: &Settings,
    data: &DataFolder,
    serving: Serving,
) -> anyhow::Result<Wired> {
    let (database, server_hold) = connect_as_server(settings, data).await?;
    let now = jiff::Timestamp::now();
    let UpToDate { keys, backup } = bring_up_to_date(&database, data, settings, now).await?;
    // The master key gets an access list of its own on Windows (M1-F22), also a key file made
    // just now.
    protect_key_files(&data.keys()).map_err(|reason| {
        anyhow!(
            message::data_folder_protect_failed(message::DataFolderProtectFailed {
                path: &data.keys().display(),
                reason: &reason
            })
            .render()
        )
    })?;
    let seal = LogSeal::new(&keys, data.security_log_anchor());
    let csrf = CsrfKey::from_bytes(keys.csrf_key().to_bytes());
    let storage = AuthStorage::new(database.clone(), Arc::clone(&keys), seal.clone());
    settle_keys_and_backups(&storage, &keys, data).await?;
    let (files, preview_shut_in) = server_store(settings, data, &database, &keys).await?;
    if let Some(backup) = backup {
        // Like every backup, the one before the upgrade has its record and its line in the
        // security log, written now that the database has the table for it.
        record_made(&storage, &backup.file, BackupMaker::Upgrade, now).await?;
    }
    let name = Message::from(message::APP_NAME).render();
    if settings.public_url.is_empty() {
        // The sign-in of AI apps names the server only by it, never by the address a request names
        // (ADR-0042): without it, apps cannot find the sign-in.
        tracing::warn!("no public address is set: AI apps cannot find the sign-in");
    }
    // Passkeys are tied to a host name; a server reached by an IP address cannot offer them.
    let passkeys = RelyingParty::from_public_url(&settings.public_url, &name)
        .and_then(|party| Passkeys::new(&party))
        .inspect_err(|error| {
            tracing::warn!(cause = %error, "passkeys are off: the public address cannot be used for them");
        })
        .ok();
    let services = AuthServices::new(
        storage,
        Arc::new(SystemClock),
        PasswordHasher::new().map_err(|error| anyhow!(error.to_string()))?,
        passkeys,
        csrf,
        FailureLimits::new(settings.limits.sign_in_failures_per_minute),
        name,
    )
    .with_setup_code_file(Arc::new(SetupCodeOnDisk(data.setup_code_file())))
    .with_exports(Arc::new(bb_files::DiskExports::new(data.exports())))
    .with_replay_list(Arc::new(ReplayListOnDisk::new(data.replay_list())))
    .with_files(Arc::clone(&files) as Arc<dyn bb_app::files::FileStore>)
    .with_scanner(Arc::new(bb_files::ClamdScanner::default()))
    .with_backups(Arc::new(server_backups(
        database.clone(),
        DataFolder::existing(data.root())
            .ok_or_else(|| anyhow!(message::cli_no_data(data.root().display()).render()))?,
        Arc::clone(&keys),
        Arc::clone(&files),
    )))
    .with_mailer(Arc::new(SmtpMailer))
    .with_ai_provider(Arc::new(HttpAiProvider))
    .with_public_url(settings.public_url.clone())
    .with_mail_batch(settings.mail_batch)
    .with_waiting(settings.max_connections, Arc::new(RuntimePause));
    // A server that runs as a service writes its log to a file, which a job rotates (M1-F61).
    let services = match crate::log::server_log_file() {
        Some(file) => services.with_server_log(file),
        None => services,
    };
    let probe = Probe::new(
        database,
        seal,
        database_kind(settings.database_url.as_deref()),
        serving.certificate,
        services.log_writes(),
        data.root().to_path_buf(),
    )
    .with_host(host_paths(settings))
    .with_preview_shut_in(preview_shut_in)
    .with_files(Arc::clone(&files))
    .with_database_certificate_unchecked(certificate_unchecked(settings))
    .with_own_certificate(own_certificate(settings, data));
    // The first start: the starting roles (and the Administrator role of the people who were
    // administrators in M1), the issue types and kinds of relation, then the setup code.
    let setup_code = first_start(&services)
        .await
        .map_err(|error| anyhow!(error.to_string()))?
        .map(|code| code.as_str().to_owned());
    // The jobs that come back every day (clearing old drafts, catching the history up) are queued
    // at every start; the job worker (`bb-jobs`) does them (ADR-0017, M3-F30, M3-F71).
    services
        .ctx(RequestInfo::default())
        .start_daily_jobs()
        .await
        .map_err(|error| anyhow!(error.to_string()))?;
    // The lines of the replay list that a stop left waiting in the database go to its file now,
    // not only with the next change (ADR-0044, decision 8).
    services
        .ctx(RequestInfo::default())
        .write_replay_list()
        .await;
    let services = Arc::new(services);
    let mcp = bb_mcp::router(bb_mcp::McpOptions {
        api: services.clone(),
    });
    Ok(Wired {
        jobs: Arc::clone(&services),
        auth: AuthHandle::new(services),
        mcp,
        probe: ProbeHandle::new(Arc::new(probe)),
        setup_code,
        server_hold,
    })
}

#[cfg(test)]
#[path = "tests/wiring.rs"]
pub(crate) mod tests;
