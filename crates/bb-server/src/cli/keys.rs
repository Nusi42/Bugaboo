//! The commands that make and drop master keys (SEC-16, SEC-20): `bugaboo rotate-key` and
//! `bugaboo keys drop <id>`. A key that wrapped a backup is kept through every rotation, because
//! Bugaboo cannot know where copies of the backup lie; only `keys drop` gives it up, after it named
//! the backups it finds that need the key.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::anyhow;
use bb_app::backups::{KeysDone, backups_folder_of, record_keys_done};
use bb_app::context::SystemIds;
use bb_core::message::{self, Message};
use bb_core::technical::TechnicalName;
use bb_store::backup::{backups_of, needs_key};
use bb_store::{AuthStorage, KeyRing, SecretProblem, StoreError};
use clap::Args;
use jiff::Timestamp;

use super::backup::folder_of_the_settings_as_it_is;
use super::secrets::{command_line, open};
use super::{StoreArgs, text};
use crate::data_folder::{DataFolder, protect_key_files};
use crate::output;

/// What `bugaboo keys drop` is told.
#[derive(Args, Clone, Default)]
pub(crate) struct DropArgs {
    #[command(flatten)]
    pub(super) store: StoreArgs,
    /// The ID of the old master key, like `k1`.
    #[arg(help = text(message::CLI_HELP_KEYS_DROP_KEY))]
    pub(super) key: String,
    #[arg(long, help = text(message::CLI_HELP_KEYS_DROP_CONFIRM))]
    pub(super) confirm: bool,
}

/// The IDs in one line of words.
fn named(ids: &[TechnicalName]) -> String {
    let ids: Vec<&str> = ids.iter().map(TechnicalName::as_str).collect();
    ids.join(", ")
}

/// `bugaboo rotate-key`: adds a new master key, wraps every stored secret with it and drops the
/// old keys that nothing uses any more. It names the keys it keeps for older backups, and says that
/// the new key is not exported yet.
pub(super) async fn rotate_key(args: &StoreArgs) -> anyhow::Result<()> {
    let (settings, store) = open(args, "rotate-key", None).await?;
    let secrets = store
        .database
        .rotate_master_key(&store.keys, Timestamp::now())
        .await?;
    // The new key file was written beside the old one and renamed: it gets its own access list.
    let data = DataFolder::existing(&settings.data_dir)
        .ok_or_else(|| anyhow!(message::cli_no_data(settings.data_dir.display()).render()))?;
    protect_key_files(&data.keys()).map_err(|reason| anyhow!(reason))?;
    output::line(&message::keys_rotated(i64::try_from(secrets).unwrap_or(i64::MAX)).render());
    let newest = store.keys.newest()?;
    let mut kept = store.keys.kept_for_backups()?;
    kept.retain(|id| id != newest.id());
    if !kept.is_empty() {
        output::line(&message::keys_kept_for_backups(named(&kept)).render());
    }
    Ok(())
}

/// Every backup in the folder of the settings and in the data folder that needs the key `id`: an
/// encrypted one it opens, or one that is not encrypted whose stored secrets it may have wrapped. A
/// backup whose start cannot be read stops the command: it may need the key. A folder that is not
/// there holds none, and is not made.
async fn needing(
    storage: &AuthStorage,
    keys: &KeyRing,
    data: &DataFolder,
    id: &TechnicalName,
) -> anyhow::Result<Vec<PathBuf>> {
    let folder =
        folder_of_the_settings_as_it_is(data, backups_folder_of(storage).await?.as_deref())?;
    let mut found = Vec::new();
    for (_, path) in backups_of(&folder, &data.backups())? {
        let needed = needs_key(&path, id, keys)
            .map_err(|_| anyhow!(message::keys_drop_unreadable_backup(path.display()).render()))?;
        if needed {
            found.push(path);
        }
    }
    Ok(found)
}

/// `bugaboo keys drop <id>`: names the backups here that need the key and says that copies
/// elsewhere cannot be opened any more; with `--confirm` it drops the key.
pub(super) async fn drop_key(args: &DropArgs) -> anyhow::Result<()> {
    let refused = |problem: &StoreError| match problem {
        StoreError::Secret(SecretProblem::UnknownKey) => {
            anyhow!(message::keys_drop_unknown(&args.key).render())
        }
        StoreError::Secret(SecretProblem::KeyInUse) => {
            anyhow!(message::keys_drop_in_use(&args.key).render())
        }
        StoreError::BackupRunning => {
            anyhow!(message::keys_drop_backup_running(&args.key).render())
        }
        other => anyhow!("{other}"),
    };
    let (settings, store) = open(&args.store, "keys drop", Some(Path::new(&args.key))).await?;
    let data = DataFolder::existing(&settings.data_dir)
        .ok_or_else(|| anyhow!(message::cli_no_data(settings.data_dir.display()).render()))?;
    let id = TechnicalName::new(&args.key)
        .map_err(|_| anyhow!(message::keys_drop_unknown(&args.key).render()))?;
    store
        .database
        .may_drop_master_key(&store.keys, &id)
        .await
        .map_err(|error| refused(&error))?;
    let storage = AuthStorage::new(
        store.database.clone(),
        Arc::clone(&store.keys),
        store.seal.clone(),
    );
    // Held from before the backups that need the key are looked for until it is dropped: no
    // backup copies a secret of the key meanwhile.
    let no_backup = store
        .keys
        .no_backup_running()
        .map_err(|error| refused(&error))?;
    let needing = needing(&storage, &store.keys, &data, &id).await?;
    if needing.is_empty() {
        output::line(&message::keys_drop_none_here(&args.key).render());
    } else {
        output::warning(&message::keys_drop_needed(&args.key).render());
        for path in &needing {
            output::line(&path.display().to_string());
        }
    }
    output::warning(&message::keys_drop_copies(&args.key).render());
    if !args.confirm {
        let again = command_line(
            &format!("keys drop {} --confirm", args.key),
            &args.store,
            None,
        );
        return Err(anyhow!(message::keys_drop_not_confirmed(&again).render()));
    }
    store
        .database
        .drop_master_key(&store.keys, &id, &no_backup)
        .await
        .map_err(|error| refused(&error))?;
    protect_key_files(&data.keys()).map_err(|reason| anyhow!(reason))?;
    record_keys_done(
        &storage,
        &mut SystemIds,
        KeysDone::Dropped(&id),
        Timestamp::now(),
    )
    .await
    .map_err(|error| anyhow!("{error:?}"))?;
    output::line(&Message::render(&message::keys_dropped(&args.key)));
    Ok(())
}

#[cfg(test)]
#[path = "../tests/keys.rs"]
mod tests;
