//! The scenarios of the links, follows and ready-made pages of documents (ADR-0007): the
//! preparation, the call, and how many events the call added. `events.rs` names each once.

use bb_core::document::EntryKind;
use bb_core::id::{IssueId, ProjectId};

use super::scenarios::{Added, a_project, measured, text, token};
use super::scenarios_documents::an_entry;
use super::scenarios_issues::an_issue;
use super::world::World;
use crate::documents::{DocumentView, LinkDocument, link_document, unlink_document};

/// A page and an issue of one project.
async fn a_page_and_an_issue(world: &World) -> Result<(ProjectId, DocumentView, IssueId), String> {
    let project = a_project(world, "ACME").await?;
    let page = an_entry(world, project, EntryKind::Page, "Runbook").await?;
    let issue = an_issue(world, project).await?;
    Ok((project, page, issue))
}

/// The input of a link between the page and the issue.
fn the_link(
    world: &World,
    project: ProjectId,
    page: &DocumentView,
    issue: IssueId,
) -> LinkDocument {
    LinkDocument {
        session_token: token(world),
        project: project.to_string(),
        document: page.id.to_string(),
        issue: issue.to_string(),
    }
}

pub(crate) async fn link_document_scenario(world: &World) -> Added {
    let (project, page, issue) = a_page_and_an_issue(world).await?;
    measured(
        &world.store,
        link_document(&world.ctx(), the_link(world, project, &page, issue)),
    )
    .await
}

pub(crate) async fn unlink_document_scenario(world: &World) -> Added {
    let (project, page, issue) = a_page_and_an_issue(world).await?;
    link_document(&world.ctx(), the_link(world, project, &page, issue))
        .await
        .map_err(text)?;
    measured(
        &world.store,
        unlink_document(&world.ctx(), the_link(world, project, &page, issue)),
    )
    .await
}
