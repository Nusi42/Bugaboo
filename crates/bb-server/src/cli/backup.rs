//! The commands of backups (OPS-07, ADR-0046): `bugaboo backup` creates one while the server may
//! run, `bugaboo backup list` lists them, and `bugaboo restore <file>` puts one back with the
//! server stopped, as the account that owns the data folder.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::anyhow;
use bb_app::backups::{backups_folder_of, record_backup_run};
use bb_app::context::SystemIds;
use bb_core::backup::manifest::BackupProblem;
use bb_core::backup::run::{BackupEvent, BackupMaker, BackupRun, CreatedFile};
use bb_core::event::{Actor, Channel};
use bb_core::id::{BackupId, EventId};
use bb_core::message::{self, Message};
use bb_files::StoredFiles;
use bb_store::backup::{
    BackupPlaces, RestoreFailure, RestoreInput, RestoreReport, RestoreTarget, backups_of,
};
use bb_store::{AuthStorage, KeyRing, LogSeal, OpenMode, StoreError};
use clap::{Args, Subcommand};
use jiff::Timestamp;

use super::secrets::{command_line, open, require_own_installation, summarize};
use super::{StoreArgs, load_settings, text};
use crate::backup_form;
use crate::data_folder::{DataFolder, create_private, open_to_others};
use crate::file_storage::{open_files, write_mark};
use crate::output;
use crate::probe::log_state;
use crate::wiring::connect;

/// What `bugaboo backup` is told.
#[derive(Args, Clone, Default)]
pub(crate) struct BackupArgs {
    #[command(flatten)]
    store: StoreArgs,
    #[arg(long, help = text(message::CLI_HELP_BACKUP_TO))]
    to: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<BackupCommand>,
}

#[derive(Subcommand, Clone)]
enum BackupCommand {
    #[command(about = text(message::CLI_ABOUT_BACKUP_LIST))]
    List,
}

/// What `bugaboo restore` is told.
#[derive(Args, Clone, Default)]
pub(crate) struct RestoreArgs {
    #[command(flatten)]
    store: StoreArgs,
    #[arg(help = text(message::CLI_HELP_RESTORE_FILE))]
    file: PathBuf,
    #[arg(long, help = text(message::CLI_HELP_REPLAY_LIST))]
    replay_list: Option<PathBuf>,
}

/// Where the backups of an installation go, where they are made (the backups folder of the data
/// folder), what they copy besides the database (the stored files, from the store the settings
/// name) and the keys that seal them.
pub(crate) fn places(
    data: &DataFolder,
    folder: PathBuf,
    keys: Arc<KeyRing>,
    files: Arc<StoredFiles>,
) -> BackupPlaces {
    BackupPlaces {
        folder,
        work: data.backups(),
        files,
        replay_list: data.replay_list(),
        write_replay_list: Arc::new(crate::replay_list::write_list),
        keys,
        free_room: bb_files::free_room,
    }
}

/// The folder of the backups: the one given, made for its owner only and refused when others can
/// open it, or the backups folder of the data folder.
pub(crate) fn backup_folder(data: &DataFolder, to: Option<&Path>) -> anyhow::Result<PathBuf> {
    let Some(folder) = to else {
        return Ok(data.backups());
    };
    create_private(folder).map_err(|error| anyhow!(error.message()))?;
    if open_to_others(folder) {
        return Err(anyhow!(
            message::backups_folder_not_private(folder.display()).render()
        ));
    }
    Ok(folder.to_path_buf())
}

/// The folder the setting `backups.folder` names (`named`), as [`backup_folder`] prepares it, or
/// the backups folder of the data folder. A folder on another computer is refused: the server
/// would sign in there and copy the whole database there (ADR-0046).
pub(crate) fn folder_of_the_settings(
    data: &DataFolder,
    named: Option<&str>,
) -> anyhow::Result<PathBuf> {
    refuse_another_computer(named)?;
    backup_folder(data, named.map(Path::new))
}

/// The folder of the backups as [`folder_of_the_settings`] finds it, without making it: for the
/// commands that only look (`backup list`, `keys drop` without `--confirm`), which change nothing.
pub(crate) fn folder_of_the_settings_as_it_is(
    data: &DataFolder,
    named: Option<&str>,
) -> anyhow::Result<PathBuf> {
    refuse_another_computer(named)?;
    Ok(named.map_or_else(|| data.backups(), PathBuf::from))
}

/// Refuses a folder of the backups on a share of another computer: the server would sign in there
/// and copy the whole database there (ADR-0046).
fn refuse_another_computer(named: Option<&str>) -> anyhow::Result<()> {
    if let Some(named) = named
        && (!bb_core::settings::is_local_folder(named)
            || crate::system::on_another_computer(Path::new(named)))
    {
        return Err(anyhow!(message::backups_folder_not_local(named).render()));
    }
    Ok(())
}

/// `bugaboo backup` and `bugaboo backup list`.
pub(super) async fn backup(args: &BackupArgs) -> anyhow::Result<()> {
    let (settings, store) = open(&args.store, "backup", None).await?;
    let data = DataFolder::existing(&settings.data_dir)
        .ok_or_else(|| anyhow!(message::cli_no_data(settings.data_dir.display()).render()))?;
    let storage = AuthStorage::new(
        store.database.clone(),
        Arc::clone(&store.keys),
        store.seal.clone(),
    );
    let named = backups_folder_of(&storage).await?;
    if matches!(args.command, Some(BackupCommand::List)) {
        // Looked at, not made. A folder given is listed alone; the folder of the settings with
        // what lies in the data folder beside it.
        let folder = match &args.to {
            Some(to) => to.clone(),
            None => folder_of_the_settings_as_it_is(&data, named.as_deref())?,
        };
        let beside = args
            .to
            .as_ref()
            .map_or_else(|| data.backups(), |_| folder.clone());
        let found = backups_of(&folder, &beside)?;
        if found.is_empty() {
            output::line(&message::backups_none(folder.display()).render());
        }
        for (file, path) in found {
            output::line(
                &message::backups_listed(message::BackupsListed {
                    path: &path.display(),
                    size: &size_of(file.size),
                })
                .render(),
            );
        }
        return Ok(());
    }
    let folder = match &args.to {
        Some(to) => backup_folder(&data, Some(to))?,
        None => folder_of_the_settings(&data, named.as_deref())?,
    };
    let now = Timestamp::now();
    let maker = BackupMaker::CommandLine;
    let files = open_files(&settings, &data, &store.database, &store.keys).await?;
    let form = backup_form::of_the_settings(&storage).await?;
    let created = store
        .database
        .create_backup(
            &places(&data, folder, Arc::clone(&store.keys), files),
            form,
            maker.purpose(),
            now,
        )
        .await
        .map_err(|error| match error {
            StoreError::BackupNoRoom { needed, folder } => anyhow!(
                message::backups_no_room(message::BackupsNoRoom {
                    folder: &folder.display(),
                    size: &size_of(needed),
                })
                .render()
            ),
            other => anyhow!(message::backups_failed(other).render()),
        })?;
    record_made(&storage, &created.file, maker, now).await?;
    output::line(
        &message::backups_created(message::BackupsCreated {
            name: &created.file.name.to_string(),
            path: &created.path.display(),
            size: &size_of(created.file.size),
        })
        .render(),
    );
    Ok(())
}

/// Writes the record of a backup made outside the use cases (by the command line or before an
/// upgrade), with its event and its line in the security log (ADR-0046, decision 3).
pub(crate) async fn record_made(
    storage: &AuthStorage,
    file: &CreatedFile,
    maker: BackupMaker,
    now: Timestamp,
) -> anyhow::Result<()> {
    let run = BackupRun::new(
        BackupId::generate(&mut SystemIds)?,
        BackupEvent::Made,
        file,
        maker,
        None,
        now,
    );
    let event = run.domain_event(
        EventId::generate(&mut SystemIds)?,
        Actor::System,
        Channel::System,
    )?;
    record_backup_run(storage, &run, &event, None)
        .await?
        .written?;
    Ok(())
}

fn size_of(bytes: u64) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

/// `bugaboo restore <file>`: refuses a running server and another account, then restores.
pub(super) async fn restore(args: &RestoreArgs) -> anyhow::Result<()> {
    let settings = load_settings(args.store.config.as_deref(), &args.store.settings(), false)?;
    let data = DataFolder::existing(&settings.data_dir)
        .ok_or_else(|| anyhow!(message::cli_no_data(settings.data_dir.display()).render()))?;
    require_own_installation(&data, &args.store, "restore", Some(&args.file))?;
    let Some(_stopped) = data.lock_server()? else {
        return Err(anyhow!(
            message::restore_server_running(data.root().display()).render()
        ));
    };
    let keys = Arc::new(KeyRing::open(&data.keys(), OpenMode::ExistingOnly)?);
    let seal = LogSeal::new(&keys, data.security_log_anchor());
    let more: Vec<PathBuf> = args.replay_list.iter().cloned().collect();
    let database = connect(&settings, &data).await?;
    // A server on another computer that uses the same PostgreSQL database holds it too.
    let Some(_alone) = database
        .hold_alone()
        .await
        .map_err(|error| crate::wiring::database_failed(&error))?
    else {
        return Err(anyhow!(
            Message::from(message::RESTORE_DATABASE_IN_USE).render()
        ));
    };
    // A restore writes the files into the store the settings name (ADR-0052, decision 12).
    let files = open_files(&settings, &data, &database, &keys).await?;
    let place = files.place();
    let form = backup_form::without_settings(&data, &database).await;
    let target = RestoreTarget::of(database).await;
    let result = bb_store::backup::restore(
        RestoreInput {
            archive: &args.file,
            target: &target,
            places: &places(&data, data.backups(), Arc::clone(&keys), files),
            form,
            seal: &seal,
            more_replay_lists: &more,
            now: Timestamp::now(),
        },
        &mut SystemIds,
    )
    .await;
    match result {
        Ok(report) => {
            write_mark(&data, &place)?;
            backup_form::follow_the_settings(&data, report.form);
            say(&report);
            if report.kept_encrypted {
                output::warning(&text(message::RESTORE_KEPT_ENCRYPTED));
            }
            Ok(())
        }
        Err(failure) => Err(failed(args, &failure)),
    }
}

/// What the person reads after a restore.
fn say(report: &RestoreReport) {
    output::line(&message::restore_done(report.moment).render());
    output::line(&message::restore_before(report.before.path.display()).render());
    if !report.migrations_run.is_empty() {
        output::line(
            &message::restore_migrations(size_of(report.migrations_run.len() as u64)).render(),
        );
    }
    output::line(&message::restore_signed_out(size_of(report.sessions_ended)).render());
    for line in &report.replayed {
        output::line(&message::restore_replayed(line).render());
    }
    for line in &report.not_replayed {
        output::warning(&message::restore_not_replayed(line).render());
    }
    if report.unreadable_lines > 0 {
        output::warning(
            &message::restore_unreadable_lines(size_of(report.unreadable_lines as u64)).render(),
        );
    }
    if report.nobody_decides_roles {
        output::warning(&text(message::RESTORE_NOBODY_DECIDES_ROLES));
    }
    if let Some((from, to)) = report.lost {
        output::line(
            &message::restore_lost(message::RestoreLost {
                from: &from,
                to: &to,
            })
            .render(),
        );
    }
    if let Err(error) = summarize(&log_state(&Ok(report.log))) {
        output::warning(&format!("{error:#}"));
    }
}

/// The words for a backup that was refused.
fn reason(problem: &BackupProblem) -> String {
    match problem {
        BackupProblem::Unreadable => Message::from(message::RESTORE_REASON_UNREADABLE).render(),
        BackupProblem::NewerFormat(_) => {
            Message::from(message::RESTORE_REASON_NEWER_FORMAT).render()
        }
        BackupProblem::BadName(name, _) => message::restore_reason_bad_name(name).render(),
        BackupProblem::Missing(name) => message::restore_reason_missing(name).render(),
        BackupProblem::Extra(name) => message::restore_reason_extra(name).render(),
        BackupProblem::Damaged(name) => message::restore_reason_damaged(name).render(),
        BackupProblem::NewerMigration(version) => {
            message::restore_reason_newer_migration(*version).render()
        }
        BackupProblem::ChangedMigration(version) => {
            message::restore_reason_changed_migration(*version).render()
        }
        BackupProblem::OtherDatabase(kind) => {
            message::restore_reason_other_database(format!("{kind:?}")).render()
        }
    }
}

/// The error of a restore that failed, with what to do next.
fn failed(args: &RestoreArgs, failure: &RestoreFailure) -> anyhow::Error {
    let path = args.file.display();
    if let Some(before) = &failure.before {
        let again = command_line("restore", &args.store, Some(before));
        return anyhow!(
            message::restore_failed(message::RestoreFailed {
                before: &before.display(),
                command: &again,
                reason: &failure.error
            })
            .render()
        );
    }
    match &failure.error {
        StoreError::BackupRefused(problem) => {
            anyhow!(
                message::restore_refused(message::RestoreRefused {
                    path: &path,
                    reason: &reason(problem)
                })
                .render()
            )
        }
        StoreError::KeysDoNotOpen | StoreError::BackupNotSealed => {
            let import = import_line(args);
            if matches!(failure.error, StoreError::BackupNotSealed) {
                anyhow!(
                    message::restore_not_sealed(message::RestoreNotSealed {
                        command: &import,
                        path: &path
                    })
                    .render()
                )
            } else {
                anyhow!(
                    message::restore_keys_do_not_open(message::RestoreKeysDoNotOpen {
                        command: &import,
                        path: &path
                    })
                    .render()
                )
            }
        }
        StoreError::BackupKeyMissing(key) => anyhow!(
            message::restore_key_missing(message::RestoreKeyMissing {
                command: &import_line(args),
                key: &key,
                path: &path
            })
            .render()
        ),
        other => anyhow!("{other}"),
    }
}

/// The command that copies the key files of another installation, or of an export, in here.
fn import_line(args: &RestoreArgs) -> String {
    command_line(
        "keys import",
        &args.store,
        Some(Path::new(
            &Message::from(message::KEYS_FOLDER_PLACEHOLDER).render(),
        )),
    )
}

#[cfg(test)]
#[path = "../tests/backup.rs"]
pub(super) mod tests;

#[cfg(test)]
#[path = "../tests/exit_demo_m9.rs"]
mod exit_demo_m9;

#[cfg(test)]
#[path = "../tests/exit_demo_m11_store.rs"]
mod exit_demo_m11_store;
