//! Migration 88: which master keys were exported, and an installation that exists keeps its backups
//! as they were until somebody switches the encryption on (SEC-20, ADR-0046, amendment "backups
//! are encrypted").
//!
//! The setting `backups.encrypted` starts *on*. Where people already work, the old behaviour is
//! written down as the organization's own value, *off*: nobody told them yet that the keys are
//! needed to open an encrypted backup. A new installation runs its migrations before setup makes
//! the first person, so it gets no row and its backups are encrypted.
//!
//! The key of the setting is written here as the program named it when the migration was made.

use sea_query::{ColumnDef, Table};

use super::Step;
use super::m0059_ai_switches_kept::keep_for_people;
use crate::schema::KeyExportRow;

/// The setting whose default is new.
const ENCRYPTED: &str = "backups.encrypted";

/// What an installation had before it, as a stored value (JSON).
const OFF: &str = "false";

pub(super) fn steps() -> Vec<Step> {
    vec![
        Step::Table(
            Table::create()
                .table(KeyExportRow::Table)
                .col(
                    ColumnDef::new(KeyExportRow::KeyId)
                        .text()
                        .not_null()
                        .primary_key(),
                )
                .col(
                    ColumnDef::new(KeyExportRow::ExportedAt)
                        .big_integer()
                        .not_null(),
                )
                .to_owned(),
        ),
        Step::SeedAt(Box::new(|now| keep_for_people(ENCRYPTED, OFF, now))),
    ]
}

#[cfg(test)]
mod tests {
    use bb_app::backups::backup_form_of;
    use bb_core::backup::form::BackupForm;
    use bb_core::backup::key_export::ENCRYPTION_MIGRATION;
    use bb_core::id::UserId;
    use bb_testing::{TestResult, each_database};

    use super::super::Database;
    use crate::db::StoredId as _;
    use crate::keys::KeyRing;
    use crate::test_support::{at, ids, insert_old_person};
    use crate::{AuthStorage, LogSeal};

    /// The form the setting gives a backup of `database`.
    async fn form(
        database: &Database,
    ) -> Result<BackupForm, Box<dyn std::error::Error + Send + Sync>> {
        let folder = tempfile::tempdir()?;
        let keys = std::sync::Arc::new(KeyRing::open_or_create(folder.path())?);
        let seal = LogSeal::new(&keys, folder.path().join("head.log"));
        Ok(backup_form_of(&AuthStorage::new(database.clone(), keys, seal)).await?)
    }

    #[tokio::test]
    async fn sec_20_an_existing_installation_is_asked_first() -> TestResult {
        each_database("sec_20_migration_88_keeps", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate_until(27, at(0)).await?;
            insert_old_person(&database, UserId::generate(&mut ids()).stored()).await?;
            database
                .migrate_until(ENCRYPTION_MIGRATION - 1, at(1))
                .await?;
            assert!(!database.asks_about_encryption().await?);
            assert_eq!(
                database.migrate_until(ENCRYPTION_MIGRATION, at(2)).await?,
                [ENCRYPTION_MIGRATION]
            );
            assert!(database.asks_about_encryption().await?);
            assert_eq!(form(&database).await?, BackupForm::Open);
            Ok(())
        })
        .await
    }

    #[tokio::test]
    async fn sec_20_migration_88_leaves_a_new_installation_with_encrypted_backups() -> TestResult {
        each_database("sec_20_migration_88_new", async |db| {
            let database = Database::connect(db.url()).await?;
            database.migrate(at(0)).await?;
            assert_eq!(form(&database).await?, BackupForm::Encrypted);
            Ok(())
        })
        .await
    }
}
