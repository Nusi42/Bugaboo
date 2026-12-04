//! What the person may do in each of some projects, read once for a screen (PLAN-06, PRIV-13): the
//! board of a saved search spans projects it does not know beforehand, so it asks for the projects
//! of its cards, and the screens of documents ask for theirs. One read for every screen that needs
//! the person's permissions in projects (coding-standards §1).
//!
//! It answers only the person's own permissions, never anybody else's, and only in projects they
//! see: a project they do not see and a project that does not exist are both left out, so the
//! answer tells nothing about either. Only a session reaches it, like the rest of the person's own
//! data (ADR-0025, decision 8).

use std::collections::BTreeSet;

use bb_core::ErrorCode;
use bb_core::id::ProjectId;
use bb_policy::{Authorized, Masked, Permission, Place};
use serde::Serialize;

use crate::auth::{AppError, AuthStore, Ctx};

/// The most projects one read asks about: more than a screen shows at once.
pub const PROJECTS_ASKED_MAX: usize = 100;

/// Ask what the person may do in these projects.
pub struct OwnPermissionsQuery {
    /// The secret of the session of the request.
    pub session_token: String,
    /// The projects, by their IDs; each is answered once.
    pub projects: Vec<ProjectId>,
}

/// What the person may do in one project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OwnProjectPermissions {
    /// The project.
    pub project: ProjectId,
    /// What the person may do there.
    pub permissions: Vec<Permission>,
}

/// What the person may do in each of the projects asked about that they see.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OwnPermissions {
    /// One for each project asked about that the person sees, in the order of their IDs.
    pub projects: Vec<OwnProjectPermissions>,
}

impl Masked for OwnPermissions {}

/// What the person may do in each of `projects` that they see.
///
/// # Errors
/// `request.invalid` for more than [`PROJECTS_ASKED_MAX`] projects; `auth.not-signed-in` without a
/// session, and the answer of the person's own data for an access key.
pub async fn own_permissions<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: OwnPermissionsQuery,
) -> Result<Authorized<OwnPermissions>, AppError> {
    let actor = ctx.inbox_owner(&input.session_token).await?;
    let asked: BTreeSet<ProjectId> = input.projects.into_iter().collect();
    if asked.len() > PROJECTS_ASKED_MAX {
        return Err(ErrorCode::InvalidRequest.into());
    }
    // The person's evaluations of the projects they see are decided in memory from one read, so a
    // project asked about costs no read of its own.
    let shown = ctx.shown_with_levels_to(&actor).await?;
    ctx.remember_projects(&shown);
    let mut projects = Vec::new();
    for project in asked {
        if !shown.sees(project) {
            continue;
        }
        let held = ctx.evaluation_of(&actor, Place::Project(project)).await?;
        if held.sees_project() {
            projects.push(OwnProjectPermissions {
                project,
                permissions: held.permissions().iter().copied().collect(),
            });
        }
    }
    let organization = ctx.evaluation_of(&actor, Place::Organization).await?;
    Ok(organization.authorize(OwnPermissions { projects }))
}
