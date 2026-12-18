//! The commands of backups: `bugaboo backup`, `backup list` and `restore` (OPS-07, ADR-0046), and
//! `keys import`.

use bb_testing::TestResult;

use super::super::files::open_kind;
use super::super::files::tests::{add_file, installation_in_s3, objects_in, opened, read};
use super::super::secrets::tests::installation;
use super::super::secrets::{export_keys, import_keys};
use bb_app::files::FileStore as _;
use bb_core::backup::form::BackupForm;
use bb_core::backup::name::Purpose;
use bb_core::files::FileStoreKind;
use bb_testing::s3::FakeS3;

use super::*;
use crate::file_storage::check_mark;
use crate::wiring::tests::put_setting;
use bb_store::backup::{backups_in, key_needed};

pub(crate) fn backup_args(store: &StoreArgs) -> BackupArgs {
    BackupArgs {
        store: store.clone(),
        to: None,
        command: None,
    }
}

pub(crate) fn restore_args(store: &StoreArgs, file: &Path) -> RestoreArgs {
    RestoreArgs {
        store: store.clone(),
        file: file.to_path_buf(),
        replay_list: None,
    }
}

/// Whether `bytes` holds `part` as it is.
fn holds(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

/// Names `folder` in the setting of the folder of the backups.
async fn name_backups_folder(store: &StoreArgs, folder: &Path) -> TestResult {
    put_setting(
        &opened(store).await?.1.database,
        Timestamp::now(),
        bb_core::settings::BACKUPS_FOLDER.definition().key(),
        bb_core::settings::SettingValue::Text(folder.to_string_lossy().into_owned()),
    )
    .await?;
    Ok(())
}

#[tokio::test]
async fn ops_07_the_commands_back_up_list_and_restore_an_installation() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    backup(&backup_args(&store)).await?;
    let found = backups_in(&data.backups())?;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0.purpose, Purpose::ByHand);
    backup(&BackupArgs {
        command: Some(BackupCommand::List),
        ..backup_args(&store)
    })
    .await?;
    restore(&restore_args(&store, &found[0].1)).await?;
    // The backup of the present is there beside the one restored, and the log still verifies.
    assert_eq!(backups_in(&data.backups())?.len(), 2);
    super::super::secrets::verify_security_log(&store).await?;
    Ok(())
}

#[tokio::test]
async fn ops_07_the_command_line_writes_into_the_folder_of_the_settings() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    // What the command left in the data folder while no folder was named.
    backup(&backup_args(&store)).await?;
    let named = folder.path().join("named");
    name_backups_folder(&store, &named).await?;
    backup(&backup_args(&store)).await?;
    assert_eq!(backups_in(&named)?.len(), 1);
    assert_eq!(backups_in(&data.backups())?.len(), 1);
    // Both are found together, each once, also when the setting names the data folder's own.
    assert_eq!(backups_of(&named, &data.backups())?.len(), 2);
    assert_eq!(backups_of(&data.backups(), &data.backups())?.len(), 1);
    // A folder given on the command line still wins.
    let given = folder.path().join("given");
    backup(&BackupArgs {
        to: Some(given.clone()),
        ..backup_args(&store)
    })
    .await?;
    assert_eq!(backups_in(&given)?.len(), 1);
    assert_eq!(backups_in(&named)?.len(), 1);
    // A share of another computer is refused here as it is by the server.
    let error = folder_of_the_settings(&data, Some("//fileserver/backups"))
        .err()
        .ok_or("a backup may go to a share")?;
    assert!(error.to_string().contains("another computer"), "{error:#}");
    Ok(())
}

#[tokio::test]
async fn ops_07_restore_refuses_a_running_server_and_another_account() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    backup(&backup_args(&store)).await?;
    let file = backups_in(&data.backups())?[0].1.clone();
    // A running server holds the lock of the data folder.
    let running = data.lock_server()?.ok_or("the folder was locked already")?;
    let error = restore(&restore_args(&store, &file))
        .await
        .err()
        .ok_or("the restore went on beside a running server")?;
    assert!(format!("{error:#}").contains("Stop it"), "{error:#}");
    assert_eq!(backups_in(&data.backups())?.len(), 1, "nothing was changed");
    drop(running);
    // Another account is refused the same way as the other commands that change the data
    // folder: the check is theirs (`require_own_installation`), and on Linux it names the owner.
    #[cfg(target_os = "linux")]
    assert!(crate::data_folder::other_owner(data.root()).is_none());
    Ok(())
}

#[tokio::test]
async fn ops_07_keys_import_is_the_twin_of_keys_export() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    let exported = folder.path().join("exported");
    export_keys(&store, &exported).await?;
    // The same keys again: nothing to replace.
    import_keys(&store, &exported).await?;
    // Other keys are never put over the keys this installation's data needs.
    let other = tempfile::tempdir()?;
    let (other_store, _) = installation(other.path()).await?;
    let others = other.path().join("exported");
    export_keys(&other_store, &others).await?;
    let before = std::fs::read(data.keys().join("master.key"))?;
    let error = import_keys(&store, &others)
        .await
        .err()
        .ok_or("a key the data needs was replaced")?;
    assert!(
        format!("{error:#}").contains("does not replace"),
        "{error:#}"
    );
    assert_eq!(std::fs::read(data.keys().join("master.key"))?, before);
    // Into a new data folder, the keys go in.
    let fresh = StoreArgs {
        data_dir: Some(folder.path().join("fresh").to_string_lossy().into_owned()),
        ..StoreArgs::default()
    };
    import_keys(&fresh, &exported).await?;
    assert_eq!(
        std::fs::read(folder.path().join("fresh").join("keys").join("master.key"))?,
        before
    );
    Ok(())
}

/// The key files of another installation, exported into a folder of `root`.
async fn foreign_keys(root: &Path) -> Result<PathBuf, bb_testing::Failure> {
    let (other_store, _) = installation(root).await?;
    let exported = root.join("exported");
    export_keys(&other_store, &exported).await?;
    Ok(exported)
}

/// The files of the keys folder, by name and bytes.
fn key_folder(data: &DataFolder) -> Result<Vec<(String, Vec<u8>)>, std::io::Error> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(data.keys())? {
        let entry = entry?;
        files.push((
            entry.file_name().to_string_lossy().into_owned(),
            std::fs::read(entry.path())?,
        ));
    }
    files.sort();
    Ok(files)
}

#[tokio::test]
async fn ops_07_keys_import_replaces_no_key_when_the_database_cannot_be_read() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    let other = tempfile::tempdir()?;
    let others = foreign_keys(other.path()).await?;
    let before = key_folder(&data)?;
    // A database that cannot be reached: whether the keys are needed cannot be told.
    let gone = folder.path().join("no-such-folder").join("gone.db");
    let down = StoreArgs {
        database_url: Some(format!("sqlite:{}?mode=ro", gone.display())),
        ..store.clone()
    };
    let error = import_keys(&down, &others)
        .await
        .err()
        .ok_or("a key was replaced while the database was down")?;
    assert!(
        format!("{error:#}").contains("could not be read"),
        "{error:#}"
    );
    assert_eq!(key_folder(&data)?, before);
    Ok(())
}

#[tokio::test]
async fn ops_07_keys_import_waits_for_the_server_to_stop() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    let exported = folder.path().join("exported");
    export_keys(&store, &exported).await?;
    let running = data.lock_server()?.ok_or("the folder was locked already")?;
    let error = import_keys(&store, &exported)
        .await
        .err()
        .ok_or("keys were imported beside a running server")?;
    assert!(format!("{error:#}").contains("Stop it"), "{error:#}");
    drop(running);
    Ok(())
}

#[tokio::test]
async fn ops_07_keys_import_into_a_new_folder_puts_every_key_in_place() -> TestResult {
    let folder = tempfile::tempdir()?;
    let other = tempfile::tempdir()?;
    let others = foreign_keys(other.path()).await?;
    let fresh = StoreArgs {
        data_dir: Some(folder.path().join("fresh").to_string_lossy().into_owned()),
        ..StoreArgs::default()
    };
    import_keys(&fresh, &others).await?;
    let data = DataFolder::existing(&folder.path().join("fresh")).ok_or("no data folder")?;
    let mut expected = Vec::new();
    for name in bb_store::KEY_BACKUP_FILES {
        expected.push((name.to_owned(), std::fs::read(others.join(name))?));
    }
    expected.sort();
    // Every key, and nothing staged left behind.
    assert_eq!(key_folder(&data)?, expected);
    Ok(())
}

#[cfg(windows)]
#[tokio::test]
async fn sec_16_the_master_key_has_its_own_access_list_on_windows() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (_, data) = installation(folder.path()).await?;
    let output = std::process::Command::new(
        crate::system::system_tool("icacls.exe").map_err(|said| said.render())?,
    )
    .arg(data.keys().join("master.key"))
    .output()?;
    let list = String::from_utf8_lossy(&output.stdout);
    // Every entry is the file's own: none is inherited from the folder (`(I)`), and the
    // administrators of the computer (a SID that no language changes) may read it.
    assert!(output.status.success(), "{list}");
    assert!(!list.contains("(I)"), "{list}");
    let administrators = std::process::Command::new(
        crate::system::system_tool("icacls.exe").map_err(|said| said.render())?,
    )
    .arg(data.keys().join("master.key"))
    .arg("/findsid")
    .arg(format!("*{}", crate::data_folder::ADMINISTRATORS_SID))
    .output()?;
    assert!(administrators.status.success());
    assert!(
        String::from_utf8_lossy(&administrators.stdout).contains("master.key"),
        "the administrators are not on the list"
    );
    Ok(())
}

#[tokio::test]
async fn ops_07_a_failed_restore_puts_each_path_and_command_in_its_place() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, _data) = installation(folder.path()).await?;
    let file = folder.path().join("chosen.bbak");
    let args = RestoreArgs {
        store,
        file: file.clone(),
        replay_list: None,
    };
    let chosen = file.display().to_string();
    for error in [StoreError::BackupNotSealed, StoreError::KeysDoNotOpen] {
        let failure = RestoreFailure {
            error,
            before: None,
        };
        let text = failed(&args, &failure).to_string();
        assert!(
            text.starts_with(&format!("The backup {chosen} was not restored")),
            "{text}"
        );
        let command = text.rsplit(": ").next().unwrap_or_default();
        assert!(command.contains("keys import"), "{text}");
    }
    let before = folder.path().join("before.bbak");
    let failure = RestoreFailure {
        error: StoreError::BackupNotSealed,
        before: Some(before.clone()),
    };
    let text = failed(&args, &failure).to_string();
    let reason = StoreError::BackupNotSealed.to_string();
    assert!(
        text.starts_with(&format!("The restore stopped half way: {reason}.")),
        "{text}"
    );
    assert!(
        text.contains(&format!("is in the backup {}.", before.display())),
        "{text}"
    );
    assert!(text.contains("run: ") && text.contains("restore"), "{text}");
    Ok(())
}

#[tokio::test]
async fn sec_16_a_restore_writes_the_replay_list_privately() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    backup(&backup_args(&store)).await?;
    let file = backups_in(&data.backups())?[0].1.clone();
    // A list that somebody opened to the other accounts of the computer.
    let list = data.replay_list();
    std::fs::create_dir_all(list.parent().ok_or("no folder")?)?;
    std::fs::write(
        &list,
        "2026-11-02T10:00:00Z switch-off 0195f7a0-0000-4000-8000-000000000001\n",
    )?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&list, std::fs::Permissions::from_mode(0o644))?;
    }
    #[cfg(windows)]
    {
        let output = std::process::Command::new("icacls")
            .arg(&list)
            .args(["/grant", "*S-1-5-32-545:R"])
            .output()?;
        assert!(output.status.success());
    }
    restore(&RestoreArgs {
        store: store.clone(),
        file,
        replay_list: None,
    })
    .await?;
    assert!(std::fs::read_to_string(&list)?.contains("switch-off"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(std::fs::metadata(&list)?.permissions().mode() & 0o077, 0);
    }
    #[cfg(windows)]
    {
        let sddl = crate::data_folder::rights::access_list(&list).ok_or("no access list")?;
        assert_eq!(
            bb_core::access_list::open_to_many(&sddl),
            Some(false),
            "{sddl}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn ops_07_the_server_makes_no_backup_into_a_share_of_another_computer() -> TestResult {
    use bb_app::backups::BackupFiles as _;
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    let settings = load_settings(store.config.as_deref(), &store.settings(), false)?;
    let database = connect(&settings, &data).await?;
    let keys = Arc::new(KeyRing::open(&data.keys(), OpenMode::ExistingOnly)?);
    let files = Arc::new(StoredFiles::on_disk(
        data.files(),
        bb_files::PreviewCommand::in_process(),
    ));
    let backups = crate::wiring::server_backups(database, data, keys, files);
    for share in ["\\\\fileserver\\backups", "//fileserver/backups"] {
        let refused = backups
            .create(
                Some(share.to_owned()),
                BackupForm::Encrypted,
                Purpose::Regular,
                Timestamp::now(),
                None,
            )
            .await
            .err()
            .ok_or("a backup went to a share")?;
        assert!(
            refused.to_string().contains("another computer"),
            "{refused}"
        );
    }
    // A folder of this computer is not taken for a share.
    assert!(!crate::system::on_another_computer(folder.path()));
    assert!(!crate::system::on_another_computer(
        &folder.path().join("not-there-yet")
    ));
    Ok(())
}

#[tokio::test]
async fn att_06_a_backup_holds_the_files_of_the_s3_compatible_store_and_a_restore_puts_them_back()
-> TestResult {
    let folder = tempfile::tempdir()?;
    let fake = FakeS3::start().await?;
    let (args, data) = installation_in_s3(folder.path(), &fake).await?;
    let (settings, store) = opened(&args).await?;
    let s3 = open_kind(FileStoreKind::S3, &settings, &data, &store).await?;
    check_mark(&s3, &data, &store.database).await?;
    let bytes = b"a contract, kept in the storage".to_vec();
    let hash = add_file(&s3, &store, &bytes).await?;
    drop(store);

    backup(&backup_args(&args)).await?;
    let found = backups_in(&data.backups())?;
    let (_, archive, _) = found.last().ok_or("a backup")?;
    // A new installation encrypts its backups, the files of the storage included (SEC-20).
    assert!(key_needed(archive)?.is_some());
    assert!(!holds(&std::fs::read(archive)?, &bytes));
    // The storage loses the file; the restore puts it back there from the backup.
    s3.delete(hash).await?;
    assert!(read(&s3, hash).await?.is_none());
    restore(&restore_args(&args, archive)).await?;
    assert_eq!(read(&s3, hash).await?, Some(bytes));
    assert_eq!(objects_in(&fake).len(), 1);
    assert!(
        !data.files().join("content").exists(),
        "nothing went to this computer"
    );
    Ok(())
}

#[tokio::test]
async fn sec_20_the_command_line_makes_a_backup_in_the_form_of_the_setting() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    assert_eq!(
        backup_form::remembered(&data),
        Some(BackupForm::Encrypted),
        "the first start wrote it down"
    );
    put_setting(
        &opened(&store).await?.1.database,
        Timestamp::now(),
        bb_core::settings::BACKUPS_ENCRYPTED.definition().key(),
        bb_core::settings::SettingValue::Bool(false),
    )
    .await?;
    backup(&backup_args(&store)).await?;
    let (_, open, _) = backups_in(&data.backups())?.pop().ok_or("no backup")?;
    assert_eq!(key_needed(&open)?, None);

    // A restore takes the open one; the backup of the present it makes first is encrypted, as the
    // file says. The restored setting says *not encrypted*: a restore never lowers the protection,
    // so backups stay encrypted, in the setting and in the file.
    restore(&restore_args(&store, &open)).await?;
    let before: Vec<_> = backups_in(&data.backups())?
        .into_iter()
        .filter(|(_, path, _)| path != &open)
        .collect();
    let [(_, before, _)] = before.as_slice() else {
        return Err(format!("one more backup was expected: {before:?}").into());
    };
    assert!(key_needed(before)?.is_some());
    assert_eq!(backup_form::remembered(&data), Some(BackupForm::Encrypted));
    let database = opened(&store).await?.1.database;
    assert_eq!(
        database.stored_backup_form().await?,
        Some(BackupForm::Encrypted)
    );
    database.close().await;
    // And the encrypted one is taken as well.
    restore(&restore_args(&store, before)).await?;
    Ok(())
}

#[tokio::test]
async fn sec_20_the_backup_before_an_upgrade_takes_the_stricter_of_the_file_and_the_setting()
-> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    let database = opened(&store).await?.1.database;
    let key = bb_core::settings::BACKUPS_ENCRYPTED.definition().key();
    // Another server with a data folder of its own switched it on in the shared database; this
    // folder still says *not encrypted*.
    backup_form::remember(&data, BackupForm::Open)?;
    assert_eq!(
        backup_form::without_settings(&data, &database).await,
        BackupForm::Encrypted
    );
    put_setting(
        &database,
        Timestamp::now(),
        key,
        bb_core::settings::SettingValue::Bool(false),
    )
    .await?;
    assert_eq!(
        backup_form::without_settings(&data, &database).await,
        BackupForm::Open
    );
    // And the other way round: the file asks for more than the setting.
    backup_form::remember(&data, BackupForm::Encrypted)?;
    assert_eq!(
        backup_form::without_settings(&data, &database).await,
        BackupForm::Encrypted
    );
    database.close().await;
    Ok(())
}

#[tokio::test]
async fn sec_20_listing_backups_makes_no_folder() -> TestResult {
    let folder = tempfile::tempdir()?;
    let (store, data) = installation(folder.path()).await?;
    let named = folder.path().join("named-but-not-there");
    name_backups_folder(&store, &named).await?;
    let given = folder.path().join("given-but-not-there");
    for to in [None, Some(given.clone())] {
        backup(&BackupArgs {
            command: Some(BackupCommand::List),
            to,
            ..backup_args(&store)
        })
        .await?;
    }
    assert!(!named.exists());
    assert!(!given.exists());
    assert!(data.backups().exists());
    Ok(())
}

#[tokio::test]
async fn sec_20_keys_import_of_another_master_key_forgets_the_exports() -> TestResult {
    use bb_app::backups::BackupStore as _;
    let folder = tempfile::tempdir()?;
    // A database that holds nothing the keys protect, with an export written down.
    let data = DataFolder::prepare(&folder.path().join("data"))?;
    let keys = KeyRing::open_or_create(&data.keys())?;
    let database = bb_store::Database::connect_file(&data.database_file()).await?;
    database.migrate(Timestamp::now()).await?;
    assert!(!database.holds_key_bound_data().await?);
    let newest = keys.newest()?;
    database
        .put_key_export_alone(newest.id(), Timestamp::now())
        .await?;
    database.close().await;
    let store = StoreArgs {
        data_dir: Some(data.root().to_string_lossy().into_owned()),
        ..StoreArgs::default()
    };
    let other = tempfile::tempdir()?;
    let others = foreign_keys(other.path()).await?;
    import_keys(&store, &others).await?;
    // The imported key has the same ID, and was not exported from here.
    let (_, opened) = open(&store, "keys import", None).await?;
    assert_eq!(opened.keys.newest()?.id(), newest.id());
    assert_eq!(
        std::fs::read(data.keys().join(bb_store::MASTER_KEY_FILE))?,
        std::fs::read(others.join(bb_store::MASTER_KEY_FILE))?
    );
    // Forgotten as every change of the exports is: with its line in the security log, which the
    // imported log key signs.
    let logged = opened.database.security_log_entries(0, 100).await?;
    assert!(
        logged.iter().any(|entry| entry.action.as_str()
            == bb_core::sign_in::SecurityAction::KeysImported.code()
            && entry.person.is_none()),
        "{logged:?}"
    );
    let storage = AuthStorage::new(opened.database, opened.keys, opened.seal);
    assert_eq!(storage.newest_key_exported_at().await?, None);
    storage.database().clone().close().await;
    super::super::secrets::verify_security_log(&store).await?;
    Ok(())
}

/// A data folder without keys whose built-in database cannot be read, and the keys exported from
/// another installation, which `_folders` keep.
struct Unreachable {
    data: DataFolder,
    store: StoreArgs,
    others: PathBuf,
    _folders: [tempfile::TempDir; 2],
}

impl Unreachable {
    async fn new() -> Result<Self, bb_testing::Failure> {
        let folder = tempfile::tempdir()?;
        let data = DataFolder::prepare(&folder.path().join("data"))?;
        std::fs::write(data.database_file(), b"not a database")?;
        let store = StoreArgs {
            data_dir: Some(data.root().to_string_lossy().into_owned()),
            ..StoreArgs::default()
        };
        let other = tempfile::tempdir()?;
        let others = foreign_keys(other.path()).await?;
        Ok(Self {
            data,
            store,
            others,
            _folders: [folder, other],
        })
    }

    /// The database is back, and holds an export of the newest key, made elsewhere when its ID
    /// is that of the imported one.
    async fn database_back(&self) -> Result<(KeyRing, bb_store::Database), bb_testing::Failure> {
        std::fs::remove_file(self.data.database_file())?;
        let keys = KeyRing::open_or_create(&self.data.keys())?;
        let database = bb_store::Database::connect_file(&self.data.database_file()).await?;
        database.migrate(Timestamp::now()).await?;
        database
            .put_key_export_alone(keys.newest()?.id(), Timestamp::now())
            .await?;
        Ok((keys, database))
    }

    /// Whether the database forgot the exports and the mark is gone.
    async fn forgotten(&self) -> Result<bool, bb_testing::Failure> {
        use bb_app::backups::BackupStore as _;
        let (_, opened) = open(&self.store, "keys import", None).await?;
        let storage = AuthStorage::new(opened.database, opened.keys, opened.seal);
        let exported = storage.newest_key_exported_at().await?;
        storage.database().clone().close().await;
        Ok(exported.is_none() && !self.data.exports_to_forget().exists())
    }
}

#[tokio::test]
async fn sec_20_keys_import_goes_on_when_the_database_cannot_be_reached() -> TestResult {
    let at = Unreachable::new().await?;
    import_keys(&at.store, &at.others).await?;
    assert_eq!(
        std::fs::read(at.data.keys().join(bb_store::MASTER_KEY_FILE))?,
        std::fs::read(at.others.join(bb_store::MASTER_KEY_FILE))?
    );
    // The exports are not forgotten yet, and the mark says so.
    assert!(at.data.exports_to_forget().exists());
    Ok(())
}

#[tokio::test]
async fn sec_20_keys_import_forgets_the_exports_an_earlier_import_could_not() -> TestResult {
    let at = Unreachable::new().await?;
    import_keys(&at.store, &at.others).await?;
    let (_, database) = at.database_back().await?;
    database.close().await;
    // The same keys again: nothing to put in place, but the mark is still there.
    import_keys(&at.store, &at.others).await?;
    assert!(at.forgotten().await?);
    Ok(())
}

#[tokio::test]
async fn sec_20_a_start_forgets_the_exports_when_the_imported_key_was_rotated_since() -> TestResult
{
    let at = Unreachable::new().await?;
    import_keys(&at.store, &at.others).await?;
    assert!(at.data.exports_to_forget().exists());
    // A rotation changes the key file before the server starts, and its key is exported too.
    let (keys, database) = at.database_back().await?;
    database.rotate_master_key(&keys, Timestamp::now()).await?;
    database
        .put_key_export_alone(keys.newest()?.id(), Timestamp::now())
        .await?;
    database.close().await;
    let settings = load_settings(at.store.config.as_deref(), &at.store.settings(), false)?;
    drop(crate::wiring::wire(&settings, &at.data, crate::wiring::Serving::default()).await?);
    assert!(at.forgotten().await?);
    Ok(())
}

#[tokio::test]
async fn sec_20_a_failed_placing_puts_the_earlier_mark_back() -> TestResult {
    let at = Unreachable::new().await?;
    // The mark of an earlier import, and a folder where the new key file is staged, so the
    // placing fails.
    std::fs::write(
        at.data.exports_to_forget(),
        b"the mark of an earlier import",
    )?;
    let staged = at
        .data
        .keys()
        .join(format!("{}.importing", bb_store::MASTER_KEY_FILE));
    std::fs::create_dir(&staged)?;
    std::fs::write(staged.join("in the way"), b"")?;
    assert!(import_keys(&at.store, &at.others).await.is_err());
    assert_eq!(
        std::fs::read(at.data.exports_to_forget())?,
        b"the mark of an earlier import"
    );
    Ok(())
}
