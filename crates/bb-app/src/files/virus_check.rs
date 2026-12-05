//! The setting *Virus check* (ATT-05, ADR-0052, decisions 1 and 4): *Organization settings ›
//! System › Virus check*. Off at the start; an administrator gives the address of a ClamAV daemon,
//! *Check now* asks it for its version, and the setting is saved only when it answered. Switching
//! the check off while files wait lets them through only when the administrator confirms with
//! their number. Every change is an event and a line of the security log.
//!
//! The setting is changed only here (`changed_only_on_its_own_screen`): the generic routes of the
//! settings would skip the try of the daemon and the question about the waiting files.

use bb_core::ErrorCode;
use bb_core::event::{FieldChange, RecordKind};
use bb_core::file_check::{CheckProblem, ScannerAddress, ScannerText, WaitingFiles};
use bb_core::settings::{FILES_VIRUS_CHECK, Scope, SettingValue};
use bb_core::sign_in::SecurityAction;
use bb_policy::{Authorized, Masked, Permission, Place};
use serde_json::json;

use crate::auth::{AppError, AuthStore, Ctx, Stops, by, change_failed, fixed_entity, internal};
use crate::settings::field_of;

/// Read the virus check of the organization.
pub struct VirusCheckQuery {
    /// The secret of the session of the request.
    pub session_token: String,
}

/// *Check now*: ask the scanner at an address for its version, changing nothing.
pub struct CheckScannerQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The address to try; the one of the setting when it is empty.
    pub address: String,
}

/// Switch the virus check on with the address of its scanner, change the address, or switch it
/// off.
pub struct ChangeVirusCheck {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The address of the scanner; empty switches the check off.
    pub address: String,
    /// When the check is switched off while files wait: how many the person agreed to let through
    /// unchecked. Switching off is refused unless it is the number that waits.
    pub let_through: Option<u64>,
}

/// The virus check of the organization as its page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VirusCheckView {
    /// The address of the scanner; none while the check is off.
    pub address: Option<String>,
    /// The files that wait for their check, and why.
    pub waiting: WaitingFiles,
}

impl Masked for VirusCheckView {}

/// What *Check now* found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScannerAnswer {
    /// The version the scanner reported, when it answered.
    pub version: Option<ScannerText>,
    /// Why it gave no answer that counts, when it did not.
    pub problem: Option<CheckProblem>,
}

impl Masked for ScannerAnswer {}

impl<S: AuthStore> Ctx<'_, S> {
    async fn virus_check_now(&self) -> Result<VirusCheckView, AppError> {
        let waiting = self
            .store()
            .waiting_files()
            .await
            .map_err(|error| internal::<S>(&error))?;
        Ok(VirusCheckView {
            address: self
                .scanner_address()
                .await?
                .map(|address| address.to_string()),
            waiting,
        })
    }
}

/// The address written in a request: a good one, or the refusal.
fn address_of(text: &str) -> Result<ScannerAddress, AppError> {
    ScannerAddress::parse(text).ok_or_else(|| ErrorCode::VirusCheckAddressInvalid.into())
}

/// Reads the virus check of the organization: the address and the files that wait.
///
/// # Errors
/// `access.forbidden` without *Change organization settings*.
pub async fn virus_check<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: VirusCheckQuery,
) -> Result<Authorized<VirusCheckView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = ctx
        .require(
            &actor,
            Permission::ChangeOrganizationSettings,
            Place::Organization,
        )
        .await?;
    Ok(access.authorize(ctx.virus_check_now().await?))
}

/// *Check now*: asks the scanner for its version. Its answer, or why there was none, is the
/// result; nothing is changed.
///
/// # Errors
/// `access.forbidden` without *Change organization settings*, `virus-check.address-invalid` for an
/// address that is not one (or none while the check is off).
pub async fn check_scanner<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: CheckScannerQuery,
) -> Result<Authorized<ScannerAnswer>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = ctx
        .require(
            &actor,
            Permission::ChangeOrganizationSettings,
            Place::Organization,
        )
        .await?;
    let address = if input.address.trim().is_empty() {
        ctx.scanner_address()
            .await?
            .ok_or(ErrorCode::VirusCheckAddressInvalid)?
    } else {
        address_of(&input.address)?
    };
    let answer = match ctx.scanner().version(&address).await {
        Ok(version) => ScannerAnswer {
            version: Some(version),
            problem: None,
        },
        Err(problem) => ScannerAnswer {
            version: None,
            problem: Some(problem),
        },
    };
    Ok(access.authorize(answer))
}

/// Switches the virus check on, changes its scanner, or switches it off. A new address is saved
/// only when the scanner there answered; switching off while files wait lets them through, and is
/// done only when the person confirmed with their number.
///
/// # Errors
/// `access.forbidden` without *Change organization settings*, `virus-check.address-invalid`,
/// `virus-check.no-answer` when the scanner at the address did not answer, and
/// `virus-check.files-waiting` when files wait and `let_through` is not their number.
pub async fn change_virus_check<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ChangeVirusCheck,
) -> Result<Authorized<VirusCheckView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let access = ctx
        .require(
            &actor,
            Permission::ChangeOrganizationSettings,
            Place::Organization,
        )
        .await?;
    let before = ctx.scanner_address().await?;
    let after = if input.address.trim().is_empty() {
        None
    } else {
        let address = address_of(&input.address)?;
        if ctx.scanner().version(&address).await.is_err() {
            return Err(ErrorCode::VirusCheckNoAnswer.into());
        }
        Some(address)
    };
    if after == before {
        return Ok(access.authorize(ctx.virus_check_now().await?));
    }
    let waiting = if after.is_none() {
        let count = ctx
            .store()
            .waiting_files()
            .await
            .map_err(|error| internal::<S>(&error))?
            .count;
        if count > 0 && input.let_through != Some(count) {
            return Err(ErrorCode::VirusCheckFilesWaiting.into());
        }
        Some(count)
    } else {
        None
    };
    let text = |address: &Option<ScannerAddress>| {
        json!(
            address
                .as_ref()
                .map_or_else(String::new, ToString::to_string)
        )
    };
    let subject = fixed_entity(RecordKind::Setting, FILES_VIRUS_CHECK.definition().key())?;
    let event = ctx.event(
        by(actor.person.id),
        subject.clone(),
        vec![FieldChange {
            field: field_of(FILES_VIRUS_CHECK.definition().key()),
            before: Some(text(&before)),
            after: Some(text(&after)),
        }],
    )?;
    let (now, value) = (
        ctx.now(),
        SettingValue::Text(after.as_ref().map_or_else(String::new, ToString::to_string)),
    );
    let stops = Stops::aborted_as(ErrorCode::VirusCheckFilesWaiting);
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                let definition = FILES_VIRUS_CHECK.definition();
                match waiting {
                    // Switched off: the files that wait go through, and only as many as the person
                    // agreed to (more may have come meanwhile).
                    Some(count) => {
                        S::clear_setting_value(transaction, Scope::Organization, definition)
                            .await?;
                        if S::let_waiting_files_through(transaction).await? != count {
                            return Err(S::aborted());
                        }
                    }
                    None => {
                        S::put_setting_value(
                            transaction,
                            Scope::Organization,
                            definition,
                            &value,
                            now,
                            None,
                        )
                        .await?;
                    }
                }
                Ok(())
            })
        })
        .await
        .map_err(|error| change_failed::<S>(&error, stops))?;
    ctx.note(
        SecurityAction::VirusCheckChanged,
        Some(actor.person.id),
        Some(subject),
    )
    .await;
    Ok(access.authorize(ctx.virus_check_now().await?))
}
