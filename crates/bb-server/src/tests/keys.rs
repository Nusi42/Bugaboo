//! What happens to a master key that wrapped a backup (SEC-20): `rotate-key` keeps it, and only
//! `keys drop` gives it up, after naming the backups that need it.

use bb_app::backups::BackupStore as _;
use bb_store::backup::{backups_in, key_needed};
use bb_testing::{Failure, TestResult};

use super::super::backup::tests::{backup_args, restore_args};
use super::super::backup::{backup, restore};
use super::super::secrets::tests::installation;
use super::super::secrets::{export_keys, import_keys};
use super::*;

fn drop_args(store: &StoreArgs, key: &TechnicalName, confirm: bool) -> DropArgs {
    DropArgs {
        store: store.clone(),
        key: key.as_str().to_owned(),
        confirm,
    }
}

/// The IDs of the master keys in the key file, oldest first.
async fn ids(store: &StoreArgs) -> Result<Vec<TechnicalName>, Failure> {
    let (_, opened) = open(store, "keys drop", None).await?;
    let ids = opened.keys.ids()?;
    // Closed at once: a restore on Windows cannot replace a database file that is still open.
    opened.database.close().await;
    Ok(ids)
}

/// When the newest master key was exported, as the page *Backups* shows it.
async fn exported_at(store: &StoreArgs) -> Result<Option<Timestamp>, Failure> {
    let (_, store) = open(store, "keys export", None).await?;
    let storage = AuthStorage::new(store.database, store.keys, store.seal);
    Ok(storage.newest_key_exported_at().await?)
}

/// The one key of a new installation and the encrypted backup it wrapped.
async fn backed_up(
    store: &StoreArgs,
    data: &DataFolder,
) -> Result<(TechnicalName, PathBuf), Failure> {
    let key = ids(store).await?.pop().ok_or("no key")?;
    backup(&backup_args(store)).await?;
    let (_, file, _) = backups_in(&data.backups())?.pop().ok_or("no backup")?;
    assert_eq!(key_needed(&file)?.as_ref(), Some(&key));
    Ok((key, file))
}

/// The words `args` is refused with.
async fn refused(args: &DropArgs) -> Result<String, Failure> {
    let error = drop_key(args).await.err().ok_or("the key was dropped")?;
    Ok(format!("{error:#}"))
}

#[tokio::test]
async fn sec_20_an_export_is_remembered_until_there_is_a_new_key() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, _) = installation(folder.path()).await?;
    assert_eq!(exported_at(&store).await?, None);
    export_keys(&store, &folder.path().join("exported")).await?;
    assert!(exported_at(&store).await?.is_some());
    rotate_key(&store).await?;
    assert_eq!(exported_at(&store).await?, None, "the new key was not");
    export_keys(&store, &folder.path().join("again")).await?;
    assert!(exported_at(&store).await?.is_some());
    Ok(())
}

#[tokio::test]
async fn sec_20_only_a_confirmed_command_drops_the_key_of_a_backup() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    let (key, file) = backed_up(&store, &data).await?;

    // The newest key is in use, and an unknown one cannot be dropped.
    assert!(
        refused(&drop_args(&store, &key, true))
            .await?
            .contains("in use")
    );
    let unknown = TechnicalName::new("k99")?;
    assert!(
        refused(&drop_args(&store, &unknown, true))
            .await?
            .contains("no master key k99")
    );
    rotate_key(&store).await?;
    rotate_key(&store).await?;
    let kept = ids(&store).await?;
    assert_eq!(kept.len(), 2, "the key between wrapped nothing: {kept:?}");
    assert!(kept.contains(&key));

    // Without the confirmation nothing changes, and the command to run is named.
    let words = refused(&drop_args(&store, &key, false)).await?;
    assert!(
        words.contains(&format!("keys drop {} --confirm", key.as_str())),
        "{words}"
    );
    assert_eq!(ids(&store).await?, kept);
    let (_, opened) = open(&store, "keys drop", None).await?;
    let keys = Arc::clone(&opened.keys);
    let storage = AuthStorage::new(opened.database, opened.keys, opened.seal);
    assert_eq!(
        needing(&storage, &keys, &data, &key).await?,
        std::slice::from_ref(&file)
    );
    storage.database().clone().close().await;
    restore(&restore_args(&store, &file)).await?;

    drop_key(&drop_args(&store, &key, true)).await?;
    assert!(!ids(&store).await?.contains(&key));
    let error = restore(&restore_args(&store, &file))
        .await
        .err()
        .ok_or("a backup opened without its key")?;
    let words = format!("{error:#}");
    assert!(
        words.contains(&format!("the key {}", key.as_str())),
        "{words}"
    );
    assert!(words.contains("nothing was changed"), "{words}");
    Ok(())
}

#[tokio::test]
async fn sec_20_a_backup_that_cannot_be_read_keeps_every_key() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    let (key, file) = backed_up(&store, &data).await?;
    rotate_key(&store).await?;
    let head = std::fs::read(&file)?;
    std::fs::write(&file, &head[..40])?;
    let words = refused(&drop_args(&store, &key, true)).await?;
    assert!(words.contains(&file.display().to_string()), "{words}");
    assert!(ids(&store).await?.contains(&key));
    Ok(())
}

#[tokio::test]
async fn sec_20_imported_keys_are_kept_whatever_this_installation_knew() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    let (key, _) = backed_up(&store, &data).await?;
    rotate_key(&store).await?;
    let exported = folder.path().join("exported");
    export_keys(&store, &exported).await?;

    // On a new computer nobody knows what the imported keys wrapped: a rotation keeps them all.
    let other = folder.path().join("other");
    let new = DataFolder::prepare(&other.join("data"))?;
    let new_store = StoreArgs {
        data_dir: Some(new.root().to_string_lossy().into_owned()),
        ..StoreArgs::default()
    };
    import_keys(&new_store, &exported).await?;
    drop(installation(&other).await?);
    rotate_key(&new_store).await?;
    let ids = ids(&new_store).await?;
    assert_eq!(ids.len(), 3, "{ids:?}");
    assert!(ids.contains(&key));
    Ok(())
}

#[tokio::test]
async fn sec_20_keys_drop_without_confirm_makes_no_folder() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    let (key, _) = backed_up(&store, &data).await?;
    rotate_key(&store).await?;
    let named = folder.path().join("named-but-not-there");
    let (_, opened) = open(&store, "keys drop", None).await?;
    crate::wiring::tests::put_setting(
        &opened.database,
        Timestamp::now(),
        bb_core::settings::BACKUPS_FOLDER.definition().key(),
        bb_core::settings::SettingValue::Text(named.to_string_lossy().into_owned()),
    )
    .await?;
    opened.database.close().await;
    let words = refused(&drop_args(&store, &key, false)).await?;
    assert!(words.contains("--confirm"), "{words}");
    assert!(!named.exists());
    assert!(ids(&store).await?.contains(&key));
    Ok(())
}

#[tokio::test]
async fn sec_20_keys_drop_names_an_open_backup_whose_secrets_need_the_key() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    let key = ids(&store).await?.pop().ok_or("no key")?;
    let (_, opened) = open(&store, "keys drop", None).await?;
    crate::wiring::tests::put_setting(
        &opened.database,
        Timestamp::now(),
        bb_core::settings::BACKUPS_ENCRYPTED.definition().key(),
        bb_core::settings::SettingValue::Bool(false),
    )
    .await?;
    // A stored secret, which the key wraps in the copy of the backup.
    opened
        .database
        .put_secret(
            &opened.keys,
            &TechnicalName::new("mail.password")?,
            b"hunter2-mail",
            Timestamp::now(),
        )
        .await?;
    opened.database.close().await;
    backup(&backup_args(&store)).await?;
    let (_, file, _) = backups_in(&data.backups())?.pop().ok_or("no backup")?;
    assert_eq!(key_needed(&file)?, None, "the backup is not encrypted");
    rotate_key(&store).await?;
    assert!(ids(&store).await?.contains(&key), "the rotation kept it");

    // Its copy of the database holds secrets that the key wrapped: the command names it.
    let words = refused(&drop_args(&store, &key, false)).await?;
    assert!(words.contains("--confirm"), "{words}");
    let (_, opened) = open(&store, "keys drop", None).await?;
    let keys = Arc::clone(&opened.keys);
    let storage = AuthStorage::new(opened.database, opened.keys, opened.seal);
    assert_eq!(
        needing(&storage, &keys, &data, &key).await?,
        std::slice::from_ref(&file)
    );
    storage.database().clone().close().await;
    Ok(())
}
