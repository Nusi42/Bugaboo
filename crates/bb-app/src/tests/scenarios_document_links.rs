//! The scenarios of the links, follows and ready-made pages of documents (ADR-0007): the
//! preparation, the call, and how many events the call added. `events.rs` names each once.

use bb_core::document::{EntryKind, PAGE_PART};
use bb_core::edit::EditWhat;
use bb_core::event::RecordKind;
use bb_core::id::{EditorId, IssueId, ProjectId};
use bb_core::technical::TechnicalName;

use super::scenarios::{Added, a_project, measured, text, token};
use super::scenarios_documents::an_entry;
use super::scenarios_issues::an_issue;
use super::world::World;
use crate::auth::entity;
use crate::documents::{
    ChangeReadyMadePage, CreateReadyMadePage, CreateReadyMadePages, DeleteReadyMadePage,
    DocumentView, FollowDocument, LinkDocument, ReadyMadePageView, ReadyMadePagesQuery,
    SaveReadyMadePage, change_ready_made_page, create_ready_made_page, create_ready_made_pages,
    delete_ready_made_page, follow_document, link_document, ready_made_pages, save_ready_made_page,
    unfollow_document, unlink_document,
};
use crate::editing::{LockOutcome, TakeLockQuery, take_lock};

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

/// The input of a follow of the page by the administrator, who did not make it.
async fn a_follow(world: &World) -> Result<FollowDocument, String> {
    let project = a_project(world, "ACME").await?;
    let page = an_entry(world, project, EntryKind::Page, "Runbook").await?;
    let follow = || FollowDocument {
        session_token: token(world),
        project: project.to_string(),
        document: page.id.to_string(),
    };
    // The maker follows a page from the start: stop first, so the follow is new.
    unfollow_document(&world.ctx(), follow())
        .await
        .map_err(text)?;
    Ok(follow())
}

pub(crate) async fn follow_document_scenario(world: &World) -> Added {
    let follow = a_follow(world).await?;
    measured(&world.store, follow_document(&world.ctx(), follow)).await
}

pub(crate) async fn unfollow_document_scenario(world: &World) -> Added {
    let follow = a_follow(world).await?;
    let again = FollowDocument {
        session_token: follow.session_token.clone(),
        project: follow.project.clone(),
        document: follow.document.clone(),
    };
    follow_document(&world.ctx(), follow).await.map_err(text)?;
    measured(&world.store, unfollow_document(&world.ctx(), again)).await
}

/// A server that has not copied the ready-made pages in yet: the first start of a server made
/// before them. All four are one change.
pub(crate) async fn create_ready_made_pages_scenario(world: &World) -> Added {
    {
        let mut store = world.store.lock();
        store.state.ready_made_pages.clear();
        store.state.ready_made_pages_made = None;
    }
    measured(
        &world.store,
        create_ready_made_pages(&world.ctx(), CreateReadyMadePages),
    )
    .await
}

/// The first ready-made page of the organization.
async fn a_ready_made_page(world: &World) -> Result<ReadyMadePageView, String> {
    ready_made_pages(
        &world.ctx(),
        ReadyMadePagesQuery {
            session_token: token(world),
        },
    )
    .await
    .map_err(text)?
    .into_value()
    .items
    .into_iter()
    .next()
    .ok_or_else(|| "the organization has ready-made pages".to_owned())
}

pub(crate) async fn create_ready_made_page_scenario(world: &World) -> Added {
    measured(
        &world.store,
        create_ready_made_page(
            &world.ctx(),
            CreateReadyMadePage {
                session_token: token(world),
                name: "Retrospective".to_owned(),
                text: Some("## What went well".to_owned()),
            },
        ),
    )
    .await
}

pub(crate) async fn change_ready_made_page_scenario(world: &World) -> Added {
    let page = a_ready_made_page(world).await?;
    measured(
        &world.store,
        change_ready_made_page(
            &world.ctx(),
            ChangeReadyMadePage {
                session_token: token(world),
                id: page.id,
                version: page.version,
                name: Some("Product specification".to_owned()),
                position: None,
            },
        ),
    )
    .await
}

pub(crate) async fn save_ready_made_page_scenario(world: &World) -> Added {
    let page = a_ready_made_page(world).await?;
    let LockOutcome::Taken(lock) = take_lock(
        &world.ctx(),
        TakeLockQuery {
            session_token: token(world),
            what: EditWhat {
                record: entity(RecordKind::ReadyMadePage, page.id),
                part: TechnicalName::new(PAGE_PART).map_err(text)?,
            },
            editor: EditorId::from_random([6; 16]),
        },
    )
    .await
    .map_err(text)?
    .into_value() else {
        return Err("nobody else is editing the ready-made page".to_owned());
    };
    measured(
        &world.store,
        save_ready_made_page(
            &world.ctx(),
            SaveReadyMadePage {
                session_token: token(world),
                id: page.id,
                text: "## Goal".to_owned(),
                version: page.version,
                lock_token: lock.token,
            },
        ),
    )
    .await
}

pub(crate) async fn delete_ready_made_page_scenario(world: &World) -> Added {
    let page = a_ready_made_page(world).await?;
    measured(
        &world.store,
        delete_ready_made_page(
            &world.ctx(),
            DeleteReadyMadePage {
                session_token: token(world),
                id: page.id,
                version: page.version,
            },
        ),
    )
    .await
}
