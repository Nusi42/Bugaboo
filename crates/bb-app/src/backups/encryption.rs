//! Whether backups are encrypted (SEC-20, ADR-0046, amendment "backups are encrypted"). On in a new
//! installation; one that existed before starts with it off and is asked.
//!
//! Whoever loses the key files loses the encrypted backups. So switching it on is refused until an
//! export of the newest master key is recorded, and until the person confirms that the export is
//! kept somewhere else; both are checked here, whatever a screen asked. The setting is changed only
//! here (`changed_only_on_its_own_screen`): the generic routes of the settings would skip that.
//!
//! The answer is also written into a file of the data folder (`BackupFiles::remember_form`), for
//! the backup before an upgrade, which is made before the settings can be read.

use bb_core::ErrorCode;
use bb_core::backup::form::BackupForm;
use bb_core::event::{Actor, Channel, DomainEvent, EntityRef, FieldChange, RecordKind};
use bb_core::id::{EventId, IdSource};
use bb_core::settings::{BACKUPS_ENCRYPTED, Scope, SettingValue};
use bb_core::sign_in::SecurityAction;
use bb_core::technical::TechnicalName;
use bb_core::version::{Version, counted_up};
use bb_policy::{Authorized, Masked, Permission, Place};
use jiff::Timestamp;
use serde_json::json;

use crate::auth::{AppError, AuthStore, Ctx, SecurityEvent, by, fixed_entity, internal};
use crate::projects::Why;
use crate::settings::{SettingsStore, field_of};

/// The field of the event of an export that names the keys.
const EXPORTED_FIELD: &str = "keys_exported";

/// The field of the event that names the master key a person dropped.
const DROPPED_FIELD: &str = "key_dropped";

/// The field of the event that names the master keys put in place by an import.
const IMPORTED_FIELD: &str = "keys_imported";

/// Whether backups are encrypted, and whether the keys that open them are safe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupEncryption {
    /// Whether a backup made now is encrypted.
    pub encrypted: bool,
    /// When the newest master key was exported; `None` while it never was, also after a rotation
    /// made a new one.
    pub keys_exported_at: Option<Timestamp>,
    /// Counts up with every change, for the check that nobody changed it meanwhile (ADR-0019).
    pub version: i64,
}

impl Masked for BackupEncryption {}

/// Switch the encryption of backups on or off.
pub struct ChangeBackupEncryption {
    /// The session of the administrator. An access key or an agent is turned away.
    pub session_token: String,
    /// Whether backups are encrypted from now on.
    pub encrypted: bool,
    /// That the person keeps the exported keys somewhere else than on this server: needed to
    /// switch the encryption on.
    pub export_kept_elsewhere: bool,
    /// The version of the answer the person read; the change is refused when it is at another one
    /// now.
    pub version: i64,
}

/// The form the setting gives a backup made now: the one reading of the setting, for the server
/// and for the command line.
///
/// # Errors
/// The error of the store.
pub async fn backup_form_of<S: SettingsStore>(store: &S) -> Result<BackupForm, S::Error> {
    let layers = store.setting_layers(None, None).await?;
    Ok(BackupForm::of_setting(layers.yes(&BACKUPS_ENCRYPTED)))
}

impl<S: AuthStore> Ctx<'_, S> {
    /// Whether backups are encrypted, as the page *Backups* and the safety check show it.
    pub(crate) async fn backup_encryption(&self) -> Result<BackupEncryption, AppError> {
        let store = self.store();
        let failed = |error: S::Error| internal::<S>(&error);
        Ok(BackupEncryption {
            encrypted: self.backup_form().await? == BackupForm::Encrypted,
            keys_exported_at: store.newest_key_exported_at().await.map_err(failed)?,
            version: store.backup_encryption_version().await.map_err(failed)?,
        })
    }

    /// The form of a backup made now.
    pub(crate) async fn backup_form(&self) -> Result<BackupForm, AppError> {
        backup_form_of(self.store())
            .await
            .map_err(|error| internal::<S>(&error))
    }
}

/// Switches the encryption of backups on or off. Backups made before stay as they are, and both
/// kinds can be restored.
///
/// # Errors
/// `auth.access-key-not-allowed` for an access key or an agent, `access.forbidden` without
/// *Change organization settings*, `edit.version-changed`; to switch it on,
/// `backup.keys-not-exported` until the newest master key was exported, and
/// `backup.export-not-confirmed` without the confirmation.
pub async fn change_backup_encryption<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ChangeBackupEncryption,
) -> Result<Authorized<BackupEncryption>, AppError> {
    let actor = ctx.session_actor(&input.session_token).await?;
    let access = ctx
        .require(
            &actor,
            Permission::ChangeOrganizationSettings,
            Place::Organization,
        )
        .await?;
    let person = actor.person.id;
    let subject = fixed_entity(RecordKind::Setting, BACKUPS_ENCRYPTED.definition().key())?;
    let before = ctx.backup_encryption().await?;
    if before.version != input.version {
        return Err(AppError::stale(subject, Place::Organization, person));
    }
    if before.encrypted == input.encrypted {
        return Ok(access.authorize(before));
    }
    if input.encrypted {
        if before.keys_exported_at.is_none() {
            return Err(ErrorCode::BackupKeysNotExported.into());
        }
        if !input.export_kept_elsewhere {
            return Err(ErrorCode::BackupExportNotConfirmed.into());
        }
        // Before the change: if the change fails, the file asks for more than the setting, never
        // for less.
        ctx.services
            .backups
            .remember_form(BackupForm::Encrypted)
            .await
            .map_err(|error| AppError::Internal(error.to_string()))?;
    }
    let version = Version::new(input.version);
    let event = ctx.event(
        by(person),
        subject.clone(),
        vec![
            FieldChange {
                field: field_of(BACKUPS_ENCRYPTED.definition().key()),
                before: Some(json!(before.encrypted)),
                after: Some(json!(input.encrypted)),
            },
            counted_up(input.version),
        ],
    )?;
    let (now, value) = (ctx.now(), SettingValue::Bool(input.encrypted));
    let why = Why::default();
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::put_setting_value(
                    transaction,
                    Scope::Organization,
                    BACKUPS_ENCRYPTED.definition(),
                    &value,
                    now,
                    None,
                )
                .await?;
                if S::count_backup_encryption_up(transaction, version).await? {
                    Ok(())
                } else {
                    Err(stopped.stop::<S>(ErrorCode::VersionChanged))
                }
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::InvalidRequest).about(
                &subject,
                Place::Organization,
                person,
            )
        })?;
    if !input.encrypted
        && let Err(error) = ctx.services.backups.remember_form(BackupForm::Open).await
    {
        // The file still says *encrypted*: the next backup or start writes it again.
        tracing::warn!(cause = %error, "the form of the backups was not written down");
    }
    ctx.note(
        SecurityAction::BackupEncryptionChanged,
        Some(person),
        Some(subject),
    )
    .await;
    Ok(access.authorize(ctx.backup_encryption().await?))
}

/// What the command line did with the master keys.
pub enum KeysDone<'a> {
    /// `bugaboo keys export` copied them.
    Exported(&'a [TechnicalName]),
    /// `bugaboo keys drop` dropped this one.
    Dropped(&'a TechnicalName),
    /// `bugaboo keys import` put another master key file with these keys in place: none of them
    /// was exported from here.
    Imported(&'a [TechnicalName]),
}

/// Records what the command line did with the master keys, with its event and its line in the
/// security log: the keys exported, the one a person dropped, or the ones an import put in place;
/// the exports of the last two are forgotten.
///
/// # Errors
/// When the event cannot be made, or the store fails.
pub async fn record_keys_done<S: AuthStore>(
    store: &S,
    ids: &mut impl IdSource,
    done: KeysDone<'_>,
    now: Timestamp,
) -> Result<(), AppError> {
    let names =
        |keys: &[TechnicalName]| json!(keys.iter().map(TechnicalName::as_str).collect::<Vec<_>>());
    let (field, after, action) = match &done {
        KeysDone::Exported(keys) => (EXPORTED_FIELD, names(keys), SecurityAction::KeysExported),
        KeysDone::Dropped(key) => (
            DROPPED_FIELD,
            json!(key.as_str()),
            SecurityAction::KeyDropped,
        ),
        KeysDone::Imported(keys) => (IMPORTED_FIELD, names(keys), SecurityAction::KeysImported),
    };
    let (entity, event) = system_change(
        ids,
        vec![FieldChange {
            field: field.to_owned(),
            before: None,
            after: Some(after),
        }],
        now,
    )?;
    let (exported, forgotten) = match done {
        KeysDone::Exported(keys) => (keys.to_vec(), Vec::new()),
        KeysDone::Dropped(key) => (Vec::new(), vec![key.clone()]),
        KeysDone::Imported(keys) => (Vec::new(), keys.to_vec()),
    };
    store
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                for key in &exported {
                    S::put_key_export(transaction, key, now).await?;
                }
                for key in &forgotten {
                    S::forget_key_export(transaction, key).await?;
                }
                Ok(())
            })
        })
        .await
        .map_err(|error| internal::<S>(&error))?;
    store
        .append_security_log(&SecurityEvent {
            time: now,
            person: None,
            action,
            subject: Some(entity),
            network: None,
        })
        .await
        .map_err(|error| internal::<S>(&error))
}

/// A change of the system to the setting `backups.encrypted`: its subject and its event.
fn system_change(
    ids: &mut impl IdSource,
    changes: Vec<FieldChange>,
    now: Timestamp,
) -> Result<(EntityRef, DomainEvent), AppError> {
    let entity = fixed_entity(RecordKind::Setting, BACKUPS_ENCRYPTED.definition().key())?;
    let event = DomainEvent {
        id: EventId::generate(ids).map_err(|error| AppError::Internal(error.to_string()))?,
        time: now,
        actor: Actor::System,
        channel: Channel::System,
        entity: entity.clone(),
        changes,
        reason: None,
        run: None,
    };
    Ok((entity, event))
}

/// Keeps backups encrypted after a restore brought back settings that do not encrypt them (an
/// older backup, or one from before migration 88, which leaves an existing installation *off*): a
/// restore never makes backups less protected (SEC-20). Switching it off stays a person's act on
/// its own route ([`change_backup_encryption`]). A change of the system, with its event and its
/// line in the security log. Returns whether it changed the setting.
///
/// # Errors
/// When the event cannot be made, or the store fails.
pub async fn keep_backups_encrypted<S: AuthStore>(
    store: &S,
    ids: &mut impl IdSource,
    now: Timestamp,
) -> Result<bool, AppError> {
    let failed = |error: S::Error| internal::<S>(&error);
    if backup_form_of(store).await.map_err(failed)? == BackupForm::Encrypted {
        return Ok(false);
    }
    let version = store.backup_encryption_version().await.map_err(failed)?;
    let (entity, event) = system_change(
        ids,
        vec![
            FieldChange {
                field: field_of(BACKUPS_ENCRYPTED.definition().key()),
                before: Some(json!(false)),
                after: Some(json!(true)),
            },
            counted_up(version),
        ],
        now,
    )?;
    let value = SettingValue::Bool(true);
    store
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::put_setting_value(
                    transaction,
                    Scope::Organization,
                    BACKUPS_ENCRYPTED.definition(),
                    &value,
                    now,
                    None,
                )
                .await?;
                // Nobody else changes it while the server is stopped for the restore.
                S::count_backup_encryption_up(transaction, Version::new(version)).await?;
                Ok(())
            })
        })
        .await
        .map_err(failed)?;
    store
        .append_security_log(&SecurityEvent {
            time: now,
            person: None,
            action: SecurityAction::BackupEncryptionChanged,
            subject: Some(entity),
            network: None,
        })
        .await
        .map_err(failed)?;
    Ok(true)
}
