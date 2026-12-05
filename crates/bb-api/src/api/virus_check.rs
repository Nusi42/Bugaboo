//! The virus check of the organization (ATT-05, ADR-0052) below `/api/v1/admin/virus-check`: the
//! address of the ClamAV scanner and the files that wait, *Check now*, and switching the check on
//! and off. Everything here needs the permission *Change organization settings*. The setting is
//! changed only here: switching it on tries the scanner first, and switching it off while files
//! wait asks for their number.

use axum::extract::State;
use axum::response::Response;
use bb_app::files::{
    ChangeVirusCheck, CheckScannerQuery, ScannerAnswer, VirusCheckQuery, VirusCheckView,
};
use bb_core::file_check::{CheckProblem, WaitingFiles};
use bb_policy::Masked;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::auth::{
    AuthHandle, ConflictAnswer, ForbiddenAnswer, Info, InvalidAnswer, NotSignedInAnswer, Session,
    answer_authorized,
};
use crate::errors::{ApiError, ApiJson};

/// The files that wait for their virus check.
#[derive(Serialize, ToSchema)]
pub(crate) struct WaitingFilesBody {
    /// How many files wait.
    count: u64,
    /// Why the scanner gives no answer that counts, while it does not.
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<CheckProblem>,
    /// Since when it gives none.
    #[serde(skip_serializing_if = "Option::is_none")]
    failing_since: Option<String>,
}

impl From<WaitingFiles> for WaitingFilesBody {
    fn from(waiting: WaitingFiles) -> Self {
        Self {
            count: waiting.count,
            problem: waiting.problem,
            failing_since: waiting.failing_since.map(|at| at.to_string()),
        }
    }
}

/// The virus check of the organization.
#[derive(Serialize, ToSchema)]
pub(crate) struct VirusCheckBody {
    /// The address of the ClamAV scanner; missing while the check is off.
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<String>,
    /// The files that wait for their check.
    waiting: WaitingFilesBody,
    /// Counts up with every change; a change sends back the version it read.
    version: i64,
}

impl Masked for VirusCheckBody {}

impl From<&VirusCheckView> for VirusCheckBody {
    fn from(view: &VirusCheckView) -> Self {
        Self {
            address: view.address.clone(),
            waiting: view.waiting.into(),
            version: view.version,
        }
    }
}

/// What the scanner answered to *Check now*.
#[derive(Serialize, ToSchema)]
pub(crate) struct ScannerAnswerBody {
    /// The version the scanner reported, when it answered.
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    /// Why it gave no answer that counts, when it did not.
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<CheckProblem>,
}

impl Masked for ScannerAnswerBody {}

impl From<&ScannerAnswer> for ScannerAnswerBody {
    fn from(found: &ScannerAnswer) -> Self {
        Self {
            version: found
                .version
                .as_ref()
                .map(|version| version.as_str().to_owned()),
            problem: found.problem,
        }
    }
}

/// The address *Check now* tries.
#[derive(Deserialize, ToSchema)]
pub(crate) struct CheckNowBody {
    /// The address of the scanner (`host:port`, or on Linux `unix:` and the path of its socket);
    /// empty tries the one of the setting.
    #[serde(default)]
    address: String,
}

/// A change of the virus check.
#[derive(Deserialize, ToSchema)]
pub(crate) struct ChangeVirusCheckBody {
    /// The address of the scanner; empty switches the check off.
    #[serde(default)]
    address: String,
    /// When the check is switched off while files wait: how many the person agreed to let through
    /// unchecked.
    #[serde(default)]
    let_through: Option<u64>,
    /// The version of the virus check that was read.
    version: i64,
}

/// The virus check of the organization: the address of its scanner and the files that wait.
#[utoipa::path(
    get,
    path = "/api/v1/admin/virus-check",
    operation_id = "getVirusCheck",
    tag = "admin",
    responses((status = 200, description = "The virus check.", body = VirusCheckBody), NotSignedInAnswer, ForbiddenAnswer)
)]
async fn get_virus_check(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
) -> Result<Response, ApiError> {
    let view = auth
        .api()?
        .virus_check(info, VirusCheckQuery { session_token })
        .await?;
    answer_authorized(&view.map(|view| VirusCheckBody::from(&view)))
}

/// *Check now*: asks the scanner at the address for its version. Changes nothing.
#[utoipa::path(
    post,
    path = "/api/v1/admin/virus-check/check-now",
    operation_id = "checkVirusScanner",
    tag = "admin",
    request_body = CheckNowBody,
    responses((status = 200, description = "What the scanner answered, or why it did not.", body = ScannerAnswerBody), InvalidAnswer, NotSignedInAnswer, ForbiddenAnswer)
)]
async fn check_now(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiJson(body): ApiJson<CheckNowBody>,
) -> Result<Response, ApiError> {
    let answered = auth
        .api()?
        .check_scanner(
            info,
            CheckScannerQuery {
                session_token,
                address: body.address,
            },
        )
        .await?;
    answer_authorized(&answered.map(|found| ScannerAnswerBody::from(&found)))
}

/// Switches the virus check on with the address of its scanner, changes the address, or switches
/// it off. A new address is saved only when the scanner there answered; switching off while files
/// wait needs their number in `let_through` (else `virus-check.files-waiting`), and a change made
/// on another version than the one read is refused (`edit.version-changed`).
#[utoipa::path(
    put,
    path = "/api/v1/admin/virus-check",
    operation_id = "changeVirusCheck",
    tag = "admin",
    request_body = ChangeVirusCheckBody,
    responses(
        (status = 200, description = "The virus check after the change.", body = VirusCheckBody),
        (status = 502, description = "The scanner at the address did not answer (virus-check.no-answer).", body = bb_core::Problem, content_type = "application/problem+json"),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        ConflictAnswer
    )
)]
async fn change_virus_check(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiJson(body): ApiJson<ChangeVirusCheckBody>,
) -> Result<Response, ApiError> {
    let view = auth
        .api()?
        .change_virus_check(
            info,
            ChangeVirusCheck {
                session_token,
                address: body.address,
                let_through: body.let_through,
                version: body.version,
            },
        )
        .await?;
    answer_authorized(&view.map(|view| VirusCheckBody::from(&view)))
}

/// The routes of the virus check.
pub(crate) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_virus_check, change_virus_check))
        .routes(routes!(check_now))
}
