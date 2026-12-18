//! The commands that look after the secrets of an installation: checking the security log
//! (`security-log verify`, M1-F19, M1-F20) and copying the key files out and in (`keys export`,
//! M1-F22, and `keys import`). They work on the stored data and never
//! listen, so they need no port.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, anyhow};
use bb_app::backups::{KeysDone, record_keys_done};
use bb_app::context::SystemIds;
use bb_app::status::{LogBreak, LogState};
use bb_core::message::{self, Message, MessageKey};
use bb_store::AuthStorage;
use jiff::Timestamp;

use super::service::account_name;
use super::{StoreArgs, load_settings};
use crate::data_folder::{
    DataFolder, Existing, create_private, open_to_others, other_owner, protect_key_files,
    write_private,
};
use crate::probe::log_state;
use crate::wiring::{self, Store};
use crate::{config::Settings, output};

/// The first key file in `keys` that this account cannot read and change, if there is one.
/// Opening a store may write there, so a command needs both.
fn unusable_key(keys: &Path) -> Option<PathBuf> {
    std::fs::read_dir(keys)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .find(|path| {
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(path)
                .is_err()
        })
}

/// A word of a command line, in quotes when it has a space.
fn word(text: &str) -> String {
    if text.contains(char::is_whitespace) {
        format!("\"{text}\"")
    } else {
        text.to_owned()
    }
}

/// The command a person types to do again what they typed, as the right account: the arguments
/// that were given (the settings file and the data folder, and the `folder` of an export). A
/// database address is left out, because it can hold a password. When nothing names the
/// installation, the words say that the settings file of the service is meant.
pub(super) fn command_line(command: &str, args: &StoreArgs, folder: Option<&Path>) -> String {
    let mut line = format!("bugaboo {command}");
    if let Some(folder) = folder {
        line.push(' ');
        line.push_str(&word(&folder.display().to_string()));
    }
    let mut named = false;
    if let Some(config) = &args.config {
        line.push_str(" --config ");
        line.push_str(&word(&config.display().to_string()));
        named = true;
    }
    if let Some(data_dir) = &args.data_dir {
        line.push_str(" --data-dir ");
        line.push_str(&word(data_dir));
        named = true;
    }
    if !named {
        line.push(' ');
        line.push_str(&Message::from(message::KEYS_SETTINGS_PLACEHOLDER).render());
    }
    // Only that an address was given, never the address: it can hold a password.
    if args.database_url.is_some() {
        line.push(' ');
        line.push_str(&Message::from(message::KEYS_DATABASE_PLACEHOLDER).render());
    }
    line
}

/// What a person types to run `command` as `owner`, in the way of this system.
fn how_to_run(command: &str, owner: &str) -> Message {
    #[cfg(windows)]
    {
        message::keys_how_windows(message::KeysHowWindows {
            command: &command,
            owner: &owner,
        })
    }
    #[cfg(not(windows))]
    {
        message::keys_how_linux(message::KeysHowLinux {
            command: &command,
            owner: &owner,
        })
    }
}

/// Refuses to touch an installation that another account looks after, which is what a service
/// install is: a command run from the wrong account would leave files that the service cannot
/// read, or could not read the keys at all, and says how to run it as the right account.
pub(super) fn require_own_installation(
    data: &DataFolder,
    args: &StoreArgs,
    command: &str,
    folder: Option<&Path>,
) -> anyhow::Result<()> {
    let command = command_line(command, args, folder);
    if let Some(owner) = other_owner(data.root()) {
        let how = how_to_run(&command, &owner).render();
        return Err(anyhow!(
            message::keys_not_owner(message::KeysNotOwner {
                how: &how,
                owner: &owner,
                path: &data.root().display()
            })
            .render()
        ));
    }
    if unusable_key(&data.keys()).is_some() {
        let how = how_to_run(&command, &account_name()).render();
        return Err(anyhow!(
            message::keys_no_access(message::KeysNoAccess {
                how: &how,
                path: &data.keys().display()
            })
            .render()
        ));
    }
    Ok(())
}

/// The installation the command works on, found from the settings, and its opened store.
pub(super) async fn open(
    args: &StoreArgs,
    command: &str,
    folder: Option<&Path>,
) -> anyhow::Result<(Settings, Store)> {
    let settings = load_settings(args.config.as_deref(), &args.settings(), false)?;
    // A built-in database that is not there means the data folder is the wrong one: opening it
    // would make a new, empty database.
    let data = DataFolder::existing(&settings.data_dir)
        .filter(|data| settings.database_url.is_some() || data.database_file().is_file())
        .ok_or_else(|| anyhow!(message::cli_no_data(settings.data_dir.display()).render()))?;
    require_own_installation(&data, args, command, folder)?;
    let store = wiring::open_store(&settings, &data).await?;
    Ok((settings, store))
}

/// The sentence for why a chain breaks.
const fn reason_key(reason: LogBreak) -> MessageKey {
    match reason {
        LogBreak::Gap => message::SECURITY_LOG_REASON_GAP,
        LogBreak::BrokenLink => message::SECURITY_LOG_REASON_BROKEN_LINK,
        LogBreak::ChangedContent => message::SECURITY_LOG_REASON_CHANGED_CONTENT,
        LogBreak::Checkpoint => message::SECURITY_LOG_REASON_CHECKPOINT,
        LogBreak::Truncated => message::SECURITY_LOG_REASON_TRUNCATED,
        LogBreak::Anchor => message::SECURITY_LOG_REASON_ANCHOR,
        LogBreak::Behind => message::SECURITY_LOG_REASON_BEHIND,
    }
}

/// `bugaboo security-log verify`: checks the chain, the checkpoint and the anchor file, and says
/// what the last entry is, so the person can keep a copy of it to compare later. A log with
/// entries and no anchor is a warning (nothing vouches for its end); a broken chain is an error.
pub(super) async fn verify_security_log(args: &StoreArgs) -> anyhow::Result<()> {
    let (_, store) = open(args, "security-log verify", None).await?;
    let result = store.database.verify_security_log(&store.seal).await;
    if let Err(error) = &result {
        return Err(anyhow!("{error}"))
            .context(Message::from(message::SECURITY_LOG_UNREADABLE).render());
    }
    summarize(&log_state(&result))
}

/// Says what checking the log found; an error when the chain is broken.
pub(super) fn summarize(state: &LogState) -> anyhow::Result<()> {
    match state {
        LogState::Valid {
            entries,
            head,
            anchored,
        } => {
            output::line(
                &message::security_log_valid(i64::try_from(*entries).unwrap_or(i64::MAX)).render(),
            );
            if let Some((seq, hash)) = head {
                output::line(
                    &message::security_log_head(message::SecurityLogHead {
                        hash: &hash,
                        seq: &seq,
                    })
                    .render(),
                );
            }
            if *entries > 0 && !anchored {
                output::warning(&Message::from(message::SECURITY_LOG_UNANCHORED).render());
            }
            Ok(())
        }
        LogState::Broken { seq, reason } => Err(anyhow!(
            message::security_log_broken(message::SecurityLogBroken {
                reason: &Message::from(reason_key(*reason)).render(),
                seq: &seq
            })
            .render()
        )),
        LogState::Unreadable => Err(anyhow!(
            Message::from(message::SECURITY_LOG_UNREADABLE).render()
        )),
    }
}

/// `bugaboo keys export <folder>`: copies the key files into a folder that only its owner can
/// open (a folder that others can open is refused). Every copy is a new file that is made
/// private before the key goes in; a copy that is already there is never replaced, and a run that
/// meets one takes back what it made. The database remembers which keys were exported and when,
/// never where to (SEC-20).
pub(super) async fn export_keys(args: &StoreArgs, folder: &Path) -> anyhow::Result<()> {
    let (settings, store) = open(args, "keys export", Some(folder)).await?;
    // The replay list goes beside the keys, so a computer lost with its data folder does not take
    // the list with it (ADR-0044, decision 8).
    let mut files = store.keys.backup_files().to_vec();
    if let Some(data) = DataFolder::existing(&settings.data_dir) {
        let list = data.replay_list();
        if list.is_file() {
            files.push(list);
        }
    }
    // Read before the copy: a key made meanwhile is not taken for one that was copied.
    let exported = store.keys.ids()?;
    copy_keys(&files, folder)?;
    output::line(&message::keys_exported(folder.display()).render());
    if store.database.asks_about_encryption().await? {
        let storage = AuthStorage::new(store.database, store.keys, store.seal);
        record_keys_done(
            &storage,
            &mut SystemIds,
            KeysDone::Exported(&exported),
            Timestamp::now(),
        )
        .await
        .map_err(|error| anyhow!("{error:?}"))?;
    } else {
        output::warning(&Message::from(message::KEYS_EXPORT_NOT_REMEMBERED).render());
    }
    Ok(())
}

/// `bugaboo keys import <folder>`: the twin of `keys export`. Copies the key files from `folder`
/// into the keys folder of the installation, with the server stopped. A key file that is there
/// and differs is never replaced while the database holds data that needs it (stored secrets or
/// a security log), nor when the database cannot be read to tell: the keys are imported into a
/// new data folder, and the backup restored there. The files are all made first and then put in
/// place together, so an import never stops half way.
pub(super) async fn import_keys(args: &StoreArgs, folder: &Path) -> anyhow::Result<()> {
    let settings = load_settings(args.config.as_deref(), &args.settings(), false)?;
    let data = DataFolder::prepare(&settings.data_dir)?;
    require_own_installation(&data, args, "keys import", Some(folder))?;
    let Some(_stopped) = data.lock_server()? else {
        return Err(anyhow!(
            message::keys_import_server_running(data.root().display()).render()
        ));
    };
    let failed = |error: std::io::Error| anyhow!(message::keys_export_failed(error).render());
    let mut incoming = Vec::new();
    for name in bb_store::KEY_BACKUP_FILES {
        let source = folder.join(name);
        if !source.is_file() {
            return Err(anyhow!(
                message::keys_import_missing(message::KeysImportMissing {
                    file: &name,
                    path: &folder.display()
                })
                .render()
            ));
        }
        incoming.push((name, std::fs::read(source).map_err(failed)?));
    }
    let need = keys_needed(&settings, &data).await;
    let mut changes = Vec::new();
    for (name, bytes) in incoming {
        let target = data.keys().join(name);
        match std::fs::read(&target) {
            Ok(present) if present == bytes => continue,
            Ok(_) => match &need {
                Need::No => {}
                Need::Yes => {
                    return Err(anyhow!(message::keys_import_would_replace(name).render()));
                }
                Need::Unknown(reason) => {
                    return Err(anyhow!(
                        message::keys_import_unsure(message::KeysImportUnsure {
                            file: &name,
                            reason: &reason
                        })
                        .render()
                    ));
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(failed(error)),
        }
        changes.push((target, bytes));
    }
    // The imported keys may have wrapped backups made elsewhere: without the list of those here,
    // every one of them counts as such and is kept (`KeyRing::kept_for_backups`).
    if !changes.is_empty() {
        match std::fs::remove_file(data.keys().join(bb_store::KEYS_OF_BACKUPS_FILE)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(failed(error));
            }
            _ => {}
        }
    }
    let new_master = changes
        .iter()
        .find(|(target, _)| target.ends_with(bb_store::MASTER_KEY_FILE));
    // A new master key was not exported from here, whatever its ID: the mark names the file it
    // replaces and its own until the database has forgotten the exports, here or at the next
    // start, also when this run stops before the key is in place (then the start finds the
    // replaced file in place and keeps them).
    let mark = data.exports_to_forget();
    let earlier = std::fs::read(&mark).ok();
    let marked_now = new_master.filter(|_| database_there(&settings, &data));
    if let Some((target, master)) = marked_now {
        let replaced = std::fs::read(target).ok();
        let named = wiring::import_mark(replaced.as_deref(), master);
        write_private(&mark, named.as_bytes(), Existing::Replace).map_err(failed)?;
    }
    if let Err(error) = place_together(&changes) {
        if marked_now.is_some() {
            // The master key in place stays: so does the mark of an earlier import, if any.
            let _ = match &earlier {
                Some(named) => write_private(&mark, named, Existing::Replace),
                None => std::fs::remove_file(&mark),
            };
        }
        return Err(failed(error));
    }
    protect_key_files(&data.keys()).map_err(|reason| anyhow!(reason))?;
    output::line(&message::keys_imported(folder.display()).render());
    if mark.exists() && database_there(&settings, &data) {
        forget_exports(args, &data).await;
    }
    Ok(())
}

/// Forgets the exports of the master keys now in place, as the mark asks
/// ([`wiring::forget_imported_exports`]), with the keys now in place (the security log is signed
/// with the imported log key). The keys are in place either way: a database that cannot be reached,
/// or a change that fails, is a warning, and the next start does it.
async fn forget_exports(args: &StoreArgs, data: &DataFolder) {
    let (_, store) = match open(args, "keys import", None).await {
        Ok(opened) => opened,
        Err(error) => {
            output::warning(&message::keys_import_exports_unknown(format!("{error:#}")).render());
            return;
        }
    };
    let keys = std::sync::Arc::clone(&store.keys);
    let storage = AuthStorage::new(store.database, store.keys, store.seal);
    let found = wiring::forget_imported_exports(&storage, &keys, data).await;
    if let Some(warning) = wiring::ImportMark::warning(&found) {
        output::warning(&warning);
    }
    storage.database().clone().close().await;
}

/// Whether the data of an installation needs the key files it has.
enum Need {
    /// No database yet, or one with nothing the keys protect.
    No,
    /// Stored secrets or a security log.
    Yes,
    /// The database could not be read, for this reason: nothing may be replaced.
    Unknown(String),
}

/// Whether the database of the installation holds data that its key files protect. A built-in
/// database that is not there needs nothing; any database that cannot be reached or read (the
/// server of the database is down, a wrong address, a damaged file) is [`Need::Unknown`].
async fn keys_needed(settings: &Settings, data: &DataFolder) -> Need {
    if !database_there(settings, data) {
        return Need::No;
    }
    let database = match wiring::connect(settings, data).await {
        Ok(database) => database,
        Err(error) => return Need::Unknown(format!("{error:#}")),
    };
    let held = database.holds_key_bound_data().await;
    database.close().await;
    match held {
        Ok(true) => Need::Yes,
        Ok(false) => Need::No,
        Err(error) => Need::Unknown(error.to_string()),
    }
}

/// Whether the installation has a database: one the settings name, or the built-in one's file.
fn database_there(settings: &Settings, data: &DataFolder) -> bool {
    settings.database_url.is_some() || data.database_file().is_file()
}

/// What a file is called while it waits to be put in place.
const STAGED: &str = "importing";
/// What a file it replaces is called until every file is in place.
const REPLACED: &str = "replaced";

fn beside(target: &Path, suffix: &str) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(".");
    name.push(suffix);
    PathBuf::from(name)
}

/// Puts every file in place or none: each is first made private beside its target, then the
/// files they replace step aside, then the new files move in. A failure on the way takes back
/// every step, so the folder holds the files it had.
fn place_together(changes: &[(PathBuf, Vec<u8>)]) -> std::io::Result<()> {
    let mut staged = Vec::new();
    for (target, bytes) in changes {
        let file = beside(target, STAGED);
        if let Err(error) = write_private(&file, bytes, Existing::Replace) {
            for done in &staged {
                let _ = std::fs::remove_file(done);
            }
            return Err(error);
        }
        staged.push(file);
    }
    let mut moved: Vec<(&Path, Option<PathBuf>)> = Vec::new();
    let mut result = Ok(());
    for ((target, _), file) in changes.iter().zip(&staged) {
        let aside = beside(target, REPLACED);
        let stepped = match std::fs::rename(target, &aside) {
            Ok(()) => Some(aside),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                result = Err(error);
                break;
            }
        };
        if let Err(error) = std::fs::rename(file, target) {
            if let Some(aside) = &stepped {
                let _ = std::fs::rename(aside, target);
            }
            result = Err(error);
            break;
        }
        moved.push((target, stepped));
    }
    if result.is_err() {
        for (target, aside) in moved.iter().rev() {
            match aside {
                Some(aside) => {
                    let _ = std::fs::rename(aside, target);
                }
                None => {
                    let _ = std::fs::remove_file(target);
                }
            }
        }
    } else {
        for aside in moved.iter().filter_map(|(_, aside)| aside.as_ref()) {
            let _ = std::fs::remove_file(aside);
        }
    }
    for file in &staged {
        let _ = std::fs::remove_file(file);
    }
    result
}

fn copy_keys(files: &[PathBuf], folder: &Path) -> anyhow::Result<()> {
    let failed =
        |reason: &dyn std::fmt::Display| anyhow!(message::keys_export_failed(reason).render());
    create_private(folder).map_err(|error| failed(&error))?;
    if open_to_others(folder) {
        return Err(anyhow!(
            message::keys_export_not_private(folder.display()).render()
        ));
    }
    let mut written: Vec<PathBuf> = Vec::new();
    for file in files {
        let Some(name) = file.file_name() else {
            continue;
        };
        let target = folder.join(name);
        let copied =
            std::fs::read(file).and_then(|bytes| write_private(&target, &bytes, Existing::Refuse));
        match copied {
            Ok(()) => written.push(target),
            Err(error) => {
                // A half copy never stays: what this run made is taken away again.
                for done in &written {
                    let _ = std::fs::remove_file(done);
                }
                return Err(if error.kind() == std::io::ErrorKind::AlreadyExists {
                    anyhow!(message::keys_export_exists(folder.display()).render())
                } else {
                    failed(&error)
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/secrets.rs"]
pub(super) mod tests;
