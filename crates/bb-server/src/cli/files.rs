//! The commands of the *File storage* (ATT-06, ADR-0052 decisions 10 and 11):
//!
//! - `bugaboo files secret` stores the secret of the key of S3-compatible storage, read from the
//!   standard input (never from the command line, which other accounts can see) and encrypted with
//!   the master key; it is never shown again;
//! - `bugaboo files move --to <store>`, with the server stopped, copies every file the database
//!   names from the store that holds them to the other one, checks each copy by its hash, and only
//!   then writes the mark that the server trusts. A move that stopped is started again and skips
//!   what is there; nothing is ever deleted from the old store.

use std::io::BufRead as _;

use anyhow::anyhow;
use bb_core::files::FileStoreKind;
use bb_core::message::{self, Message};
use bb_files::{Copied, StoredFiles};
use clap::{Args, Subcommand};
use jiff::Timestamp;
use zeroize::Zeroizing;

use super::secrets::open;
use super::{StoreArgs, text};
use crate::data_folder::DataFolder;
use crate::file_storage::{open_file_store, read_mark, secret_name, write_mark};
use crate::output;
use crate::wiring::{PREVIEW_COMMAND, Store, database_failed};

#[derive(Subcommand)]
pub(crate) enum FilesCommand {
    #[command(about = text(message::CLI_ABOUT_FILES_SECRET))]
    Secret(StoreArgs),
    #[command(name = "move", about = text(message::CLI_ABOUT_FILES_MOVE))]
    Move(MoveArgs),
}

/// What `bugaboo files move` is told.
#[derive(Args)]
pub(crate) struct MoveArgs {
    #[command(flatten)]
    pub(super) store: StoreArgs,
    #[arg(long, help = text(message::CLI_HELP_FILES_TO), value_parser = store_kind)]
    pub(super) to: FileStoreKind,
}

fn store_kind(word: &str) -> Result<FileStoreKind, String> {
    FileStoreKind::from_code(word).ok_or_else(|| word.to_owned())
}

/// `bugaboo files secret` and `bugaboo files move`.
pub(super) async fn files(command: FilesCommand) -> anyhow::Result<()> {
    match command {
        FilesCommand::Secret(args) => store_secret(&args).await,
        FilesCommand::Move(args) => move_files(&args).await,
    }
}

async fn store_secret(args: &StoreArgs) -> anyhow::Result<()> {
    let (_, store) = open(args, "files secret", None).await?;
    let mut line = Zeroizing::new(String::new());
    std::io::stdin().lock().read_line(&mut line)?;
    let secret = line.trim_end_matches(['\r', '\n']);
    if secret.is_empty() {
        return Err(anyhow!(Message::from(message::FILES_SECRET_EMPTY).render()));
    }
    store
        .database
        .put_secret(
            &store.keys,
            &secret_name()?,
            secret.as_bytes(),
            Timestamp::now(),
        )
        .await
        .map_err(|error| database_failed(&error))?;
    output::line(&Message::from(message::FILES_SECRET_STORED).render());
    Ok(())
}

/// What a move did.
#[derive(Default)]
struct Moved {
    copied: u64,
    there: u64,
    missing: u64,
}

async fn move_files(args: &MoveArgs) -> anyhow::Result<()> {
    let (settings, store) = open(&args.store, "files move", None).await?;
    let data = DataFolder::existing(&settings.data_dir)
        .ok_or_else(|| anyhow!(message::cli_no_data(settings.data_dir.display()).render()))?;
    let Some(_stopped) = data.lock_server()? else {
        return Err(anyhow!(
            message::files_move_server_running(data.root().display()).render()
        ));
    };
    if settings.files_store != args.to {
        return Err(anyhow!(
            message::files_move_set_first(message::FilesMoveSetFirst {
                named: &settings.files_store.code(),
                to: &args.to.code(),
            })
            .render()
        ));
    }
    let open_kind = |kind| open_kind(kind, &settings, &data, &store);
    let to = open_kind(args.to).await?;
    let marked = read_mark(&data);
    if marked == to.place().mark() {
        output::line(&message::files_move_nothing(args.to.code()).render());
        return Ok(());
    }
    // The store that holds the files is the one the mark names; the settings must still name it.
    let mut from = None;
    for kind in [FileStoreKind::ThisComputer, FileStoreKind::S3] {
        if let Ok(store) = open_kind(kind).await
            && store.place().mark() == marked
        {
            from = Some(store);
        }
    }
    let from = from.ok_or_else(|| anyhow!(message::files_move_source_unknown(&marked).render()))?;
    let hashes = store
        .database
        .stored_file_hashes()
        .await
        .map_err(|error| database_failed(&error))?;
    let moved = copy_all(&from, &to, &hashes).await?;
    write_mark(&data, &to.place())?;
    if moved.missing > 0 {
        output::warning(&message::files_move_missing(count(moved.missing)).render());
    }
    output::line(
        &message::files_move_done(message::FilesMoveDone {
            copied: count(moved.copied),
            there: count(moved.there),
            to: &to.place().kind().code(),
        })
        .render(),
    );
    Ok(())
}

pub(super) async fn open_kind(
    kind: FileStoreKind,
    settings: &crate::config::Settings,
    data: &DataFolder,
    store: &Store,
) -> anyhow::Result<StoredFiles> {
    let previews = bb_files::PreviewCommand::of_this_program(PREVIEW_COMMAND)
        .map_err(|error| anyhow!(error.to_string()))?;
    open_file_store(kind, settings, data, &store.database, &store.keys, previews).await
}

/// Copies every file, checks each copy, and stops at the first failure with what was done.
async fn copy_all(
    from: &StoredFiles,
    to: &StoredFiles,
    hashes: &[bb_core::security_log::Digest],
) -> anyhow::Result<Moved> {
    let mut moved = Moved::default();
    for (done, hash) in hashes.iter().enumerate() {
        match from.copy_into(to, *hash).await {
            Ok(Copied::Copied) => moved.copied += 1,
            Ok(Copied::There) => moved.there += 1,
            Ok(Copied::Missing) => moved.missing += 1,
            Err(error) => {
                return Err(anyhow!(
                    message::files_move_stopped(message::FilesMoveStopped {
                        done: &count(done as u64),
                        reason: &error,
                        total: &count(hashes.len() as u64),
                    })
                    .render()
                ));
            }
        }
    }
    Ok(moved)
}

fn count(number: u64) -> i64 {
    i64::try_from(number).unwrap_or(i64::MAX)
}

#[cfg(test)]
#[path = "../tests/files.rs"]
pub(super) mod tests;
