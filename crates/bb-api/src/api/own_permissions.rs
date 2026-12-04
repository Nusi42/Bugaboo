//! What the person may do in some projects, read once for a screen (PLAN-06, PRIV-13):
//! `/api/v1/me/project-permissions`. Only the person's own permissions, only in the projects they
//! see; a project they do not see and one that does not exist are both left out.

use axum::extract::State;
use axum::response::Response;
use bb_app::access::{OwnPermissions, OwnPermissionsQuery};
use bb_core::ErrorCode;
use bb_core::id::ProjectId;
use bb_policy::{Masked, Permission};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::auth::{AuthHandle, Info, InvalidAnswer, NotSignedInAnswer, Session, answer_authorized};
use crate::errors::{ApiError, ApiQuery};

/// What separates the IDs of the projects in the parameter `projects`.
const PROJECTS_SEPARATOR: char = ',';

/// The projects asked about.
#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct OwnPermissionsParams {
    /// The IDs of the projects, separated by commas; at most `PROJECTS_ASKED_MAX`. Left out, no project is asked
    /// about and the answer is empty.
    #[serde(default)]
    projects: String,
}

/// What the person may do in one project.
#[derive(Serialize, ToSchema)]
pub(crate) struct OwnProjectPermissionsBody {
    /// The ID of the project.
    project: String,
    /// What the person may do there.
    permissions: Vec<Permission>,
}

/// What the person may do in each of the projects asked about that they see.
#[derive(Serialize, ToSchema)]
pub(crate) struct OwnPermissionsBody {
    /// One for each project asked about that the person sees; none for the others.
    projects: Vec<OwnProjectPermissionsBody>,
}

impl Masked for OwnPermissionsBody {}

impl From<OwnPermissions> for OwnPermissionsBody {
    fn from(own: OwnPermissions) -> Self {
        Self {
            projects: own
                .projects
                .into_iter()
                .map(|each| OwnProjectPermissionsBody {
                    project: each.project.to_string(),
                    permissions: each.permissions,
                })
                .collect(),
        }
    }
}

/// What the person may do in each of these projects that they see: their own permissions only, so
/// a screen that spans projects (the board of a saved search) knows what to offer.
#[utoipa::path(
    get,
    path = "/api/v1/me/project-permissions",
    operation_id = "getOwnProjectPermissions",
    tag = "projects",
    params(OwnPermissionsParams),
    responses(
        (status = 200, description = "What the person may do in the projects they see.", body = OwnPermissionsBody),
        InvalidAnswer,
        NotSignedInAnswer
    )
)]
async fn get_own_project_permissions(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiQuery(params): ApiQuery<OwnPermissionsParams>,
) -> Result<Response, ApiError> {
    let projects = params
        .projects
        .split(PROJECTS_SEPARATOR)
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(|id| {
            id.parse::<ProjectId>()
                .map_err(|_| ApiError::new(ErrorCode::InvalidRequest))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let answer = auth
        .api()?
        .own_permissions(
            info,
            OwnPermissionsQuery {
                session_token,
                projects,
            },
        )
        .await?;
    answer_authorized(&answer.map(OwnPermissionsBody::from))
}

/// The route of the read.
pub(crate) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new().routes(routes!(get_own_project_permissions))
}
