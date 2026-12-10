//! The scenarios of *Recently opened* (ADR-0007, CFG-03): the preparation, the call, and how many
//! events the call added. `events.rs` names each use case once and runs them; `opened.rs` uses the
//! same preparation for the rules.

use bb_core::recently_opened::OpenedKind;

use super::scenarios::{a_project, token};
use super::scenarios_issues::an_issue;
use super::world::World;
use crate::auth::AppError;
use crate::recently_opened::{NoteOpenedQuery, open_item};

/// The request that names an issue by its ID.
pub(crate) fn issue_request(world: &World, issue: &str) -> NoteOpenedQuery {
    NoteOpenedQuery {
        session_token: token(world),
        kind: OpenedKind::Issue,
        target: issue.to_owned(),
        project: None,
    }
}

/// Opens an issue of a new project as Ada; its ID.
pub(crate) async fn opened_issue(world: &World, short_name: &str) -> Result<String, AppError> {
    let project = a_project(world, short_name)
        .await
        .map_err(AppError::Internal)?;
    let issue = an_issue(world, project)
        .await
        .map_err(AppError::Internal)?
        .to_string();
    open_item(&world.ctx(), issue_request(world, &issue)).await?;
    Ok(issue)
}
