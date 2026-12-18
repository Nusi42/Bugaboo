//! The master keys a backup needs, and the protection a restore keeps (SEC-20), on both databases:
//! a backup holds no key; a rotation while a backup is made, or after an open one, drops no key
//! the backup needs; a restore never makes backups less protected than they were.

use std::sync::Mutex;

use bb_core::backup::key_export::ENCRYPTION_MIGRATION;
use bb_core::files::{MediaType, PreviewStatus, StoredFile};
use bb_core::id::UserId;
use bb_core::settings::{BACKUPS_ENCRYPTED, SettingValue};
use bb_core::sign_in::SecurityAction;
use bb_core::technical::TechnicalName;
use sha2::{Digest as _, Sha256};

use super::*;
use crate::db::StoredId as _;
use crate::test_support::insert_old_person;

/// The stored files of the test, which rotate the master key the first time a backup fetches them:
/// after its copy of the database, before its archive.
struct RotatingFiles {
    files: Arc<dyn StoredFileCopies>,
    database: Database,
    keys: Arc<KeyRing>,
    rotated: Mutex<bool>,
}

impl StoredFileCopies for RotatingFiles {
    fn fetch<'a>(
        &'a self,
        hash: Digest,
        work: &'a Path,
    ) -> BoxFuture<'a, std::io::Result<Vec<(String, PathBuf)>>> {
        Box::pin(async move {
            let first = !std::mem::replace(&mut *self.rotated.lock().expect("the flag"), true);
            if first {
                self.database
                    .rotate_master_key(&self.keys, at(11))
                    .await
                    .map_err(std::io::Error::other)?;
            }
            self.files.fetch(hash, work).await
        })
    }

    fn room<'a>(&'a self, hashes: &'a [Digest]) -> BoxFuture<'a, std::io::Result<FilesRoom>> {
        self.files.room(hashes)
    }

    fn put_back<'a>(
        &'a self,
        path: &'a str,
        local: &'a Path,
    ) -> BoxFuture<'a, std::io::Result<()>> {
        self.files.put_back(path, local)
    }
}

/// A stored file of the installation, in its files folder and named by the database.
pub(super) async fn stored_file(
    installation: &Installation,
    database: &Database,
) -> Result<(), Failure> {
    let bytes = b"a contract, kept in the files folder";
    let hash = Digest::new(Sha256::digest(bytes).into());
    let name = hex::encode(hash.as_bytes());
    let folder = installation
        .folder
        .path()
        .join("files")
        .join("content")
        .join(&name[..2]);
    std::fs::create_dir_all(&folder)?;
    std::fs::write(folder.join(&name), bytes)?;
    database
        .put_stored_file(&StoredFile {
            hash,
            size: i64::try_from(bytes.len())?,
            media_type: MediaType::unknown(),
            preview: PreviewStatus::Without,
            created_at: at(1),
        })
        .await?;
    Ok(())
}

/// The secret of the tests, stored with the first master key.
pub(super) fn mail() -> TechnicalName {
    TechnicalName::new("mail.password").expect("a name")
}

/// Restores `backup` and reads the secret back.
pub(super) async fn restores_the_secret(installation: &Installation, backup: &Path) -> TestResult {
    installation
        .restore(backup, &[], at(20))
        .await
        .map_err(failed)?;
    let restored = installation.open().await?;
    let value = restored.get_secret(&installation.keys(), &mail()).await?;
    assert_eq!(value.as_slice(), b"hunter2-mail");
    restored.close().await;
    Ok(())
}

#[tokio::test]
async fn sec_20_a_rotation_during_a_backup_keeps_the_keys_of_its_copy() -> TestResult {
    for form in [BackupForm::Encrypted, BackupForm::Open] {
        each_database("sec_20_rotation_while_backing_up", async |db| {
            let mut installation = Installation::new(db)?;
            installation.form = form;
            let database = installation.open().await?;
            database
                .put_secret(&installation.keys(), &mail(), b"hunter2-mail", at(2))
                .await?;
            stored_file(&installation, &database).await?;
            let places = BackupPlaces {
                files: Arc::new(RotatingFiles {
                    files: Arc::clone(&installation.places.files),
                    database: database.clone(),
                    keys: installation.keys(),
                    rotated: Mutex::new(false),
                }),
                ..installation.places.clone()
            };
            let backup = database
                .create_backup(&places, form, Purpose::Regular, at(10))
                .await?;
            // The copy holds the secret wrapped by the first key, which the rotation kept.
            let ids: Vec<String> = installation
                .keys()
                .ids()?
                .iter()
                .map(|id| id.as_str().to_owned())
                .collect();
            assert_eq!(ids, ["k1", "k2"], "{form:?}");
            database.close().await;
            restores_the_secret(&installation, &backup.path).await
        })
        .await?;
    }
    Ok(())
}

#[tokio::test]
async fn sec_20_an_open_backup_keeps_the_keys_of_its_secrets_through_a_rotation() -> TestResult {
    each_database("sec_20_open_backup_rotation", async |db| {
        let installation = Installation::new(db)?;
        let database = installation.open().await?;
        database
            .put_secret(&installation.keys(), &mail(), b"hunter2-mail", at(2))
            .await?;
        let backup = database
            .create_backup(
                &installation.places,
                BackupForm::Open,
                Purpose::Regular,
                at(10),
            )
            .await?;
        assert_eq!(key_needed(&backup.path)?, None);
        database
            .rotate_master_key(&installation.keys(), at(11))
            .await?;
        database.close().await;
        restores_the_secret(&installation, &backup.path).await
    })
    .await
}

/// Whether the security log says that the system switched the encryption of backups on.
async fn switched_on_by_the_system(database: &Database) -> Result<bool, Failure> {
    Ok(database
        .security_log_entries(0, 100)
        .await?
        .iter()
        .any(|entry| {
            entry.action.as_str() == SecurityAction::BackupEncryptionChanged.code()
                && entry.person.is_none()
        }))
}

/// What the restored setting says now.
async fn encrypted_now(installation: &Installation) -> Result<bool, Failure> {
    let restored = installation.open().await?;
    let form = restored.stored_backup_form().await?;
    let logged = switched_on_by_the_system(&restored).await?;
    restored.close().await;
    assert!(logged, "the security log names the change");
    Ok(form == Some(BackupForm::Encrypted))
}

#[tokio::test]
async fn sec_20_a_restore_of_settings_without_encryption_keeps_backups_encrypted() -> TestResult {
    each_database("sec_20_restore_keeps_encryption", async |db| {
        let mut installation = Installation::new(db)?;
        let database = installation.open().await?;
        let mut transaction = database.begin().await?;
        crate::settings::put_organization_setting(
            &mut transaction,
            BACKUPS_ENCRYPTED.definition().key(),
            &SettingValue::Bool(false),
            at(1),
        )
        .await?;
        transaction.commit().await?;
        let backup = database
            .create_backup(
                &installation.places,
                BackupForm::Open,
                Purpose::Regular,
                at(10),
            )
            .await?;
        database.close().await;
        // Encrypted before the restore: the restored *off* does not count.
        installation.form = BackupForm::Encrypted;
        let report = installation
            .restore(&backup.path, &[], at(20))
            .await
            .map_err(failed)?;
        assert!(report.kept_encrypted);
        assert_eq!(report.form, BackupForm::Encrypted);
        assert!(encrypted_now(&installation).await?);
        // Not encrypted before: nothing is switched.
        installation.form = BackupForm::Open;
        let report = installation
            .restore(&backup.path, &[], at(30))
            .await
            .map_err(failed)?;
        assert!(!report.kept_encrypted);
        assert_eq!(report.form, BackupForm::Open);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn sec_20_a_restore_of_a_backup_from_before_the_question_keeps_backups_encrypted()
-> TestResult {
    each_database("sec_20_restore_older_keeps_encryption", async |db| {
        let mut installation = Installation::new(db)?;
        let database = installation.open_unchecked().await?;
        database.migrate_up_to(27, at(0)).await?;
        insert_old_person(&database, UserId::generate(&mut ids()).stored()).await?;
        database
            .migrate_up_to(ENCRYPTION_MIGRATION - 1, at(1))
            .await?;
        let backup = database
            .create_backup(
                &installation.places,
                BackupForm::Open,
                Purpose::Regular,
                at(10),
            )
            .await?;
        database.migrate(at(11)).await?;
        database.close().await;
        installation.form = BackupForm::Encrypted;
        let report = installation
            .restore(&backup.path, &[], at(20))
            .await
            .map_err(failed)?;
        // Migration 88 kept the people's backups as they were (*off*); the restore keeps them on.
        assert!(report.migrations_run.contains(&ENCRYPTION_MIGRATION));
        assert!(report.kept_encrypted);
        assert!(encrypted_now(&installation).await?);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn ops_07_a_backup_holds_no_keys() -> TestResult {
    each_database("ops_07_no_keys", async |db| {
        let installation = Installation::new(db)?;
        let database = installation.open().await?;
        let name = TechnicalName::new("mail.password")?;
        database
            .put_secret(&installation.keys(), &name, b"hunter2-mail", at(1))
            .await?;
        let backup = installation
            .back_up(&database, Purpose::Regular, at(2))
            .await?;
        database.close().await;
        let bytes = std::fs::read(&backup.path)?;
        let keys = installation.folder.path().join("keys");
        for entry in std::fs::read_dir(keys)? {
            let key = std::fs::read_to_string(entry?.path())?;
            // A key file holds `<id> <key>` lines; the list of the keys of backups only IDs.
            for line in key.lines() {
                let Some((_, secret)) = line.split_once(' ') else {
                    continue;
                };
                assert!(
                    !bytes
                        .windows(secret.len())
                        .any(|window| window == secret.as_bytes()),
                    "a key is in the backup"
                );
            }
        }
        assert!(!bytes.windows(12).any(|window| window == b"hunter2-mail"));
        assert!(!bytes.windows(5).any(|window| window == b"keys/"));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn sec_20_keys_drop_names_an_encrypted_backup_whose_secrets_need_the_key() -> TestResult {
    each_database("sec_20_encrypted_backup_secret_keys", async |db| {
        let mut installation = Installation::new(db)?;
        installation.form = BackupForm::Encrypted;
        let database = installation.open().await?;
        let keys = installation.keys();
        database
            .put_secret(&keys, &mail(), b"hunter2-mail", at(2))
            .await?;
        // A new key that has wrapped no secret yet: the backup is wrapped by it, and its copy
        // holds the secret the first key wraps.
        keys.add_key()?;
        let backup = installation
            .back_up(&database, Purpose::Regular, at(10))
            .await?;
        let (first, second) = (TechnicalName::new("k1")?, TechnicalName::new("k2")?);
        assert_eq!(key_needed(&backup.path)?, Some(second.clone()));
        database.rotate_master_key(&keys, at(11)).await?;
        assert!(needs_key(&backup.path, &first, &keys)?);
        assert!(needs_key(&backup.path, &second, &keys)?);
        assert!(!needs_key(&backup.path, &TechnicalName::new("k3")?, &keys)?);
        // Key files without the key of its head cannot read the list: the backup is named for
        // every key, and the administrator decides.
        let elsewhere = tempfile::tempdir()?;
        let others = KeyRing::open_or_create(elsewhere.path())?;
        assert!(needs_key(&backup.path, &second, &others)?);
        assert!(needs_key(&backup.path, &first, &others)?);
        // Nor can another key of the same ID as its head.
        others.add_key()?;
        assert!(needs_key(&backup.path, &first, &others)?);
        // An open backup names the keys of its secrets alone, not every key of the installation.
        let open = database
            .create_backup(
                &installation.places,
                BackupForm::Open,
                Purpose::Regular,
                at(12),
            )
            .await?;
        assert!(needs_key(&open.path, &TechnicalName::new("k3")?, &keys)?);
        assert!(!needs_key(&open.path, &first, &keys)?);
        database.close().await;
        Ok(())
    })
    .await
}
