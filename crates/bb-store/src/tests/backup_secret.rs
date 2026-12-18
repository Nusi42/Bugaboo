//! Encrypted backups of a whole installation (SEC-20), on both databases: made, restored, refused
//! without their key, and nothing readable left on the disk.

use super::*;
use crate::error::SecretProblem;
use bb_core::technical::TechnicalName;

/// The text of a saved change that nobody may find in a file of the backups.
const MARK: &str = "a-sentence-only-the-organization-knows";

/// An installation whose backups are encrypted, with two changes and the mark saved.
async fn encrypted(db: &TestDatabase) -> Result<(Installation, Database), Failure> {
    let mut installation = Installation::new(db)?;
    installation.form = BackupForm::Encrypted;
    let database = installation.open().await?;
    save(&database, 1).await?;
    let mut marked = event(&mut bb_app::context::SystemIds, 2);
    marked.reason = Some(MARK.to_owned());
    database.record_change(&marked, async |_| Ok(())).await?;
    Ok((installation, database))
}

/// Every file below `folder`.
fn every_file(folder: &Path) -> Result<Vec<(String, PathBuf)>, Failure> {
    Ok(files_below(folder)?)
}

/// Whether a file holds the mark, the start of a SQLite file or a member of the archive.
fn readable(path: &Path) -> Result<bool, Failure> {
    let bytes = std::fs::read(path)?;
    Ok([MARK.as_bytes(), b"SQLite format 3", b"manifest.json"]
        .iter()
        .any(|text| bytes.windows(text.len()).any(|window| window == *text)))
}

#[tokio::test]
async fn sec_20_an_encrypted_backup_restores_on_both_databases() -> TestResult {
    each_database("sec_20_restores", async |db| {
        let (installation, database) = encrypted(db).await?;
        let secret = TechnicalName::new("mail.password")?;
        database
            .put_secret(&installation.keys(), &secret, b"hunter2-mail", at(3))
            .await?;
        let backup = installation
            .back_up(&database, Purpose::Regular, at(10))
            .await?;
        assert_eq!(
            key_needed(&backup.path)?
                .as_ref()
                .map(TechnicalName::as_str),
            Some("k1")
        );
        save(&database, 3).await?;
        database.close().await;
        // Rotated since: the old key still opens the backup.
        let database = installation.open().await?;
        database
            .rotate_master_key(&installation.keys(), at(11))
            .await?;
        database.close().await;
        let report = installation
            .restore(&backup.path, &[], at(20))
            .await
            .map_err(failed)?;
        // The backup of the present is encrypted like the others, with the newest key.
        assert_eq!(
            key_needed(&report.before.path)?
                .as_ref()
                .map(TechnicalName::as_str),
            Some("k2")
        );
        let database = installation.open().await?;
        assert_eq!(saved(&database).await?, [1]);
        let value = database.get_secret(&installation.keys(), &secret).await?;
        assert_eq!(value.as_slice(), b"hunter2-mail");
        database.close().await;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn sec_20_without_its_key_a_restore_names_the_key_and_changes_nothing() -> TestResult {
    each_database("sec_20_without_key", async |db| {
        let (installation, database) = encrypted(db).await?;
        let backup = installation
            .back_up(&database, Purpose::Regular, at(10))
            .await?;
        save(&database, 3).await?;
        database.close().await;
        let elsewhere = tempfile::tempdir()?;
        let log_key = installation.folder.path().join("keys");
        let failure = installation
            .restore_with(
                &backup.path,
                &other_keys(elsewhere.path(), Some(&log_key))?,
                &[],
                at(20),
            )
            .await
            .expect_err("the key is not here");
        assert!(
            matches!(&failure.error, StoreError::BackupKeyMissing(id) if id.as_str() == "k1"),
            "{}",
            failure.error
        );
        assert!(failure.error.to_string().contains("k1"));
        assert!(failure.before.is_none(), "nothing was begun");
        assert_eq!(every_file(&installation.places.folder)?.len(), 1);
        let database = installation.open().await?;
        assert_eq!(saved(&database).await?, [1, 3]);
        database.close().await;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn sec_20_a_rotation_keeps_every_key_that_wrapped_a_backup() -> TestResult {
    each_database("sec_20_rotation", async |db| {
        let (installation, database) = encrypted(db).await?;
        let keys = installation.keys();
        let secret = TechnicalName::new("mail.password")?;
        database
            .put_secret(&keys, &secret, b"hunter2-mail", at(3))
            .await?;
        let first = installation
            .back_up(&database, Purpose::Regular, at(10))
            .await?;
        for round in 11..14 {
            database.rotate_master_key(&keys, at(round)).await?;
        }
        let names = |ids: Vec<TechnicalName>| -> Vec<String> {
            ids.iter().map(|id| id.as_str().to_owned()).collect()
        };
        // k2 and k3 wrapped no backup and went; k1 did, and stays although the file may be gone.
        std::fs::remove_file(&first.path)?;
        database.rotate_master_key(&keys, at(14)).await?;
        assert_eq!(names(keys.ids()?), ["k1", "k5"]);
        let k1 = TechnicalName::new("k1")?;
        let k5 = TechnicalName::new("k5")?;
        // The newest, and a key nobody has, are not dropped; the old one only when asked.
        let refused = database
            .drop_master_key(&keys, &k5, &keys.no_backup_running()?)
            .await;
        assert!(matches!(
            refused,
            Err(StoreError::Secret(SecretProblem::KeyInUse))
        ));
        let unknown = database
            .drop_master_key(
                &keys,
                &TechnicalName::new("k9")?,
                &keys.no_backup_running()?,
            )
            .await;
        assert!(matches!(
            unknown,
            Err(StoreError::Secret(SecretProblem::UnknownKey))
        ));
        database
            .drop_master_key(&keys, &k1, &keys.no_backup_running()?)
            .await?;
        assert_eq!(names(keys.ids()?), ["k5"]);
        let value = database.get_secret(&keys, &secret).await?;
        assert_eq!(value.as_slice(), b"hunter2-mail");
        database.close().await;
        Ok(())
    })
    .await
}

#[tokio::test]
async fn sec_20_nothing_readable_is_left_on_the_disk() -> TestResult {
    each_database("sec_20_nothing_readable", async |db| {
        let (installation, database) = encrypted(db).await?;
        let folder = installation.places.folder.clone();
        let backup = installation
            .back_up(&database, Purpose::Regular, at(10))
            .await?;
        // One file, encrypted: the copy of the database went with its folder.
        assert_eq!(every_file(&folder)?.len(), 1);
        assert_eq!(std::fs::read_dir(&folder)?.count(), 1);
        assert!(!readable(&backup.path)?);

        // A backup that fails on the way leaves nothing, and the good one before it stays.
        let broken = BackupPlaces {
            replay_list: installation.folder.path().join("keys"),
            ..installation.places.clone()
        };
        assert!(
            database
                .create_backup(&broken, installation.form, Purpose::Regular, at(11))
                .await
                .is_err()
        );
        assert_eq!(std::fs::read_dir(&folder)?.count(), 1);
        database.close().await;

        // A restore deletes what it decrypted, when it is refused and when it is done.
        let mut bytes = std::fs::read(&backup.path)?;
        let last = bytes.len() - 1;
        bytes[last] ^= 1;
        let damaged = installation.folder.path().join("damaged.backup");
        std::fs::write(&damaged, bytes)?;
        let failure = installation
            .restore(&damaged, &[], at(20))
            .await
            .expect_err("the last piece was changed");
        refused(failure)?;
        assert_eq!(std::fs::read_dir(&folder)?.count(), 1);
        installation
            .restore(&backup.path, &[], at(21))
            .await
            .map_err(failed)?;
        assert_eq!(std::fs::read_dir(&folder)?.count(), 2);
        for (_, path) in every_file(&folder)? {
            assert!(!readable(&path)?, "{}", path.display());
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn sec_20_a_backup_that_cannot_be_encrypted_is_not_made_at_all() -> TestResult {
    each_database("sec_20_no_fallback", async |db| {
        let (installation, database) = encrypted(db).await?;
        let good = installation
            .back_up(&database, Purpose::Regular, at(10))
            .await?;
        // The key file is gone while the server runs.
        std::fs::remove_file(installation.folder.path().join("keys").join("master.key"))?;
        assert!(
            installation
                .back_up(&database, Purpose::Regular, at(11))
                .await
                .is_err()
        );
        let left = backups_in(&installation.places.folder)?;
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].1, good.path);
        database.close().await;
        Ok(())
    })
    .await
}
