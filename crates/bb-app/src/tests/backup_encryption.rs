//! The setting of the encryption of backups (SEC-20): on at the start, refused until the keys were
//! exported and a person confirms it, and written down for the backup before an upgrade.

use bb_core::backup::form::BackupForm;
use bb_core::error_code::ErrorCode;
use bb_core::settings::{BACKUPS_ENCRYPTED, SettingValue};
use bb_core::sign_in::SecurityAction;
use bb_core::technical::TechnicalName;

use super::backups::{backed_up, listed};
use super::scenarios::{Added, measured, token};
use super::world::{Outcome, World};
use crate::auth::AppError;
use crate::backups::{
    BackupEncryption, ChangeBackupEncryption, KeysDone, change_backup_encryption, record_keys_done,
};
use crate::context::SystemIds;
use crate::settings::{ChangeSetting, SettingsScope, change_setting};

fn key(id: &str) -> Result<TechnicalName, Box<dyn std::error::Error + Send + Sync>> {
    Ok(TechnicalName::new(id)?)
}

async fn change(
    world: &World,
    encrypted: bool,
    export_kept_elsewhere: bool,
    version: i64,
) -> Result<BackupEncryption, AppError> {
    Ok(change_backup_encryption(
        &world.ctx(),
        ChangeBackupEncryption {
            session_token: token(world),
            encrypted,
            export_kept_elsewhere,
            version,
        },
    )
    .await?
    .into_value())
}

async fn exported(world: &World, id: &str) -> Outcome {
    let keys = [key(id)?];
    record_keys_done(
        &world.store,
        &mut SystemIds,
        KeysDone::Exported(&keys),
        world.ctx().now(),
    )
    .await?;
    Ok(())
}

/// Switches the encryption off, which needs nothing.
pub(crate) async fn change_backup_encryption_scenario(world: &World) -> Added {
    measured(
        &world.store,
        change_backup_encryption(
            &world.ctx(),
            ChangeBackupEncryption {
                session_token: token(world),
                encrypted: false,
                export_kept_elsewhere: false,
                version: 0,
            },
        ),
    )
    .await
}

fn remembered(world: &World) -> Option<BackupForm> {
    *world
        .backups
        .remembered
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn forms(world: &World) -> Vec<BackupForm> {
    world
        .backups
        .forms
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

#[tokio::test]
async fn sec_20_encryption_is_switched_on_only_with_the_keys_exported_and_confirmed() -> Outcome {
    let world = World::new().await?;
    assert!(
        listed(&world).await?.encryption.encrypted,
        "on at the start"
    );
    let off = change(&world, false, false, 0).await?;
    assert_eq!((off.encrypted, off.version), (false, 1));
    assert_eq!(remembered(&world), Some(BackupForm::Open));

    // Never exported: refused whatever the request confirms.
    assert!(matches!(
        change(&world, true, true, 1).await,
        Err(AppError::Refused(ErrorCode::BackupKeysNotExported))
    ));
    // An export of a key that is not the newest does not count.
    exported(&world, "k0").await?;
    assert!(matches!(
        change(&world, true, true, 1).await,
        Err(AppError::Refused(ErrorCode::BackupKeysNotExported))
    ));
    exported(&world, "k1").await?;
    assert!(matches!(
        change(&world, true, false, 1).await,
        Err(AppError::Refused(ErrorCode::BackupExportNotConfirmed))
    ));
    assert_eq!(remembered(&world), Some(BackupForm::Open));
    // Read before somebody else changed it.
    assert!(change(&world, true, true, 0).await.is_err());
    assert!(!listed(&world).await?.encryption.encrypted);

    let on = change(&world, true, true, 1).await?;
    assert!(on.encrypted && on.keys_exported_at.is_some());
    assert_eq!(remembered(&world), Some(BackupForm::Encrypted));
    let actions: Vec<SecurityAction> = world
        .store
        .lock()
        .log
        .iter()
        .map(|entry| entry.action)
        .filter(|action| {
            [
                SecurityAction::BackupEncryptionChanged,
                SecurityAction::KeysExported,
            ]
            .contains(action)
        })
        .collect();
    assert_eq!(
        actions,
        [
            SecurityAction::BackupEncryptionChanged,
            SecurityAction::KeysExported,
            SecurityAction::KeysExported,
            SecurityAction::BackupEncryptionChanged,
        ]
    );
    Ok(())
}

#[tokio::test]
async fn sec_20_a_backup_is_made_in_the_form_of_the_setting() -> Outcome {
    let world = World::new().await?;
    backed_up(&world).await?;
    assert_eq!(forms(&world), [BackupForm::Encrypted]);
    // Written down again with each backup: another server may have changed the setting.
    assert_eq!(remembered(&world), Some(BackupForm::Encrypted));
    change(&world, false, false, 0).await?;
    world.clock.advance(1);
    backed_up(&world).await?;
    assert_eq!(forms(&world), [BackupForm::Encrypted, BackupForm::Open]);
    Ok(())
}

#[tokio::test]
async fn sec_20_a_dropped_key_is_no_longer_exported() -> Outcome {
    let world = World::new().await?;
    exported(&world, "k1").await?;
    assert!(listed(&world).await?.encryption.keys_exported_at.is_some());
    let dropped = key("k1")?;
    record_keys_done(
        &world.store,
        &mut SystemIds,
        KeysDone::Dropped(&dropped),
        world.ctx().now(),
    )
    .await?;
    assert_eq!(listed(&world).await?.encryption.keys_exported_at, None);
    Ok(())
}

#[tokio::test]
async fn sec_20_the_generic_route_of_the_settings_does_not_switch_the_encryption() -> Outcome {
    let world = World::new().await?;
    let changed = change_setting(
        &world.ctx(),
        ChangeSetting {
            session_token: token(&world),
            scope: SettingsScope::Organization,
            key: BACKUPS_ENCRYPTED.definition().key().to_owned(),
            value: SettingValue::Bool(false),
            version: None,
        },
    )
    .await;
    assert!(changed.is_err());
    assert!(listed(&world).await?.encryption.encrypted);
    Ok(())
}
