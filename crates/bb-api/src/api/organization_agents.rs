//! The agents of the organization (AUTH-08, ADR-0029): an administrator makes one below
//! `/api/v1/organization/agents` and changes what it is for, its role, its projects, its groups and
//! its limits there. Everything an agent of either kind has is below `/api/v1/agents`: reading one,
//! pausing, resuming and stopping it, and its keys.

use axum::extract::State;
use axum::response::Response;
use bb_app::agents::{
    AgentView, ChangeAgentOfTheOrganization, CreateAgentOfTheOrganization, OrganizationPart,
    WantedAgent,
};
use bb_core::id::AgentId;
use bb_policy::{Masked, Permission, PersonRef};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use super::access_bodies::NamedRef;
use super::access_keys::ProjectLabelBody;
use super::agents::AgentBody;
use super::auth::{
    AuthHandle, ForbiddenAnswer, Info, InvalidAnswer, NotFoundAnswer, NotSignedInAnswer, Session,
    answer_authorized,
};
use super::{body_id, path_id};
use crate::errors::{ApiError, ApiJson, ApiPath};

/// What an agent of the organization has beyond what every agent has.
#[derive(Serialize, ToSchema)]
pub(crate) struct OrganizationAgentRef {
    /// What it is for.
    purpose: String,
    /// Its role. Left out when the role was deleted after the agent was stopped.
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<NamedRef>,
    /// The permissions of the role that the agent does not get, because no agent holds them.
    not_given: Vec<Permission>,
    /// The projects its role counts in, each with its sub-projects.
    projects: Vec<ProjectLabelBody>,
    /// The groups it is in. They let it pass a restriction; their roles do not count for it.
    groups: Vec<NamedRef>,
    /// Changes it may make in one import, at most.
    changes_of_an_import: i64,
    /// Who made it, as *Who sees people* says for the person asking.
    maker: PersonRef,
    /// Who changed it last. Left out when nobody has.
    #[serde(skip_serializing_if = "Option::is_none")]
    changed_by: Option<PersonRef>,
}

impl Masked for OrganizationAgentRef {}

impl From<&OrganizationPart> for OrganizationAgentRef {
    fn from(part: &OrganizationPart) -> Self {
        Self {
            purpose: part.purpose.clone(),
            role: part.role.as_ref().map(NamedRef::from),
            not_given: part.not_given.clone(),
            projects: part.projects.iter().map(ProjectLabelBody::from).collect(),
            groups: part.groups.iter().map(NamedRef::from).collect(),
            changes_of_an_import: part.changes_of_an_import,
            maker: part.made_by.clone(),
            changed_by: part.changed_by.clone(),
        }
    }
}

/// What an agent of the organization shall be.
#[derive(Deserialize, ToSchema)]
pub(crate) struct OrganizationAgentBody {
    /// What it is called; unique among the agents of the organization.
    name: String,
    /// What it is for, in a few words.
    purpose: String,
    /// The ID of its role: one that the person asking could give to a person in each of the
    /// projects.
    role: String,
    /// The IDs of the projects its role counts in, each with its sub-projects; at least one.
    projects: Vec<String>,
    /// The IDs of the groups it is in. They let it pass a restriction; their roles do not count.
    #[serde(default)]
    groups: Vec<String>,
    /// Changes it may make in one minute. Left out: what it has, or the starting limit.
    #[serde(default)]
    changes_a_minute: Option<i64>,
    /// Changes it may make in one import. Left out: what it has, or the starting limit.
    #[serde(default)]
    changes_of_an_import: Option<i64>,
}

impl TryFrom<OrganizationAgentBody> for WantedAgent {
    type Error = ApiError;

    fn try_from(body: OrganizationAgentBody) -> Result<Self, ApiError> {
        Ok(Self {
            name: body.name,
            purpose: body.purpose,
            role: body_id(&body.role)?,
            projects: body
                .projects
                .iter()
                .map(|id| body_id(id))
                .collect::<Result<_, _>>()?,
            groups: body
                .groups
                .iter()
                .map(|id| body_id(id))
                .collect::<Result<_, _>>()?,
            changes_a_minute: body.changes_a_minute,
            changes_of_an_import: body.changes_of_an_import,
        })
    }
}

/// What an agent of the organization shall be from now on.
#[derive(Deserialize, ToSchema)]
pub(crate) struct ChangeOrganizationAgentBody {
    #[serde(flatten)]
    wanted: OrganizationAgentBody,
    /// The version the person saw.
    version: i64,
}

/// Makes an agent of the organization. It starts working with its first key.
#[utoipa::path(
    post,
    path = "/api/v1/organization/agents",
    operation_id = "createOrganizationAgent",
    tag = "agents",
    request_body = OrganizationAgentBody,
    responses(
        (status = 200, description = "The agent.", body = AgentBody),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer
    )
)]
async fn create_organization_agent(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    body: Result<ApiJson<OrganizationAgentBody>, ApiError>,
) -> Result<Response, ApiError> {
    let read = body.and_then(|ApiJson(body)| WantedAgent::try_from(body));
    let wanted = auth.after_who_asks(&info, &session_token, read).await?;
    let made = auth
        .api()?
        .create_agent_of_the_organization(
            info,
            CreateAgentOfTheOrganization {
                session_token,
                wanted,
            },
        )
        .await?;
    answer_authorized(&made.map(|agent: AgentView| AgentBody::from(&agent)))
}

/// Changes an agent of the organization: its name, what it is for, its role, its projects, its
/// groups and its limits. It counts from the next request of the agent.
#[utoipa::path(
    put,
    path = "/api/v1/organization/agents/{agent}",
    operation_id = "changeOrganizationAgent",
    tag = "agents",
    params(("agent" = String, Path, description = "The ID of the agent.")),
    request_body = ChangeOrganizationAgentBody,
    responses(
        (status = 200, description = "The agent.", body = AgentBody),
        InvalidAnswer,
        NotSignedInAnswer,
        ForbiddenAnswer,
        NotFoundAnswer
    )
)]
async fn change_organization_agent(
    State(auth): State<AuthHandle>,
    Info(info): Info,
    Session(session_token): Session,
    ApiPath(agent_id): ApiPath<String>,
    body: Result<ApiJson<ChangeOrganizationAgentBody>, ApiError>,
) -> Result<Response, ApiError> {
    let read = body.and_then(|ApiJson(body)| {
        Ok((
            path_id::<AgentId>(&agent_id)?,
            WantedAgent::try_from(body.wanted)?,
            body.version,
        ))
    });
    let (id, wanted, version) = auth.after_who_asks(&info, &session_token, read).await?;
    let changed = auth
        .api()?
        .change_agent_of_the_organization(
            info,
            ChangeAgentOfTheOrganization {
                session_token,
                id,
                wanted,
                version,
            },
        )
        .await?;
    answer_authorized(&changed.map(|agent: AgentView| AgentBody::from(&agent)))
}

/// The routes of the agents of the organization.
pub(crate) fn routes<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    AuthHandle: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(create_organization_agent))
        .routes(routes!(change_organization_agent))
}
