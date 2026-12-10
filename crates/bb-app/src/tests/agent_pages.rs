//! Pages an agent makes in its run (DOC-09, ADR-0029 decision 7): `create_page` is a change of the
//! running attempt, marked *Written by an agent*; *Undo my run* takes such a page back into the
//! trash and names one a person changed since; and the preview of the undo judges every change as
//! the undo does (M10-F12), so it never counts what the undo skips.

use bb_core::ErrorCode;
use bb_core::mark::WrittenBy;
use bb_core::run::UndoSkipKind;
use serde_json::json;

use super::agent_tools::{previewed, used};
use super::agent_undo::{handed_title, may_undo, undo_input};
use super::agent_work::Handed;
use super::agents::refused;
use super::agents_switches::switched;
use super::world::{Outcome, World};
use crate::documents::{
    ChangeDocument, DeleteDocument, DocumentQuery, DocumentView, change_document, delete_document,
    document,
};
use crate::runs::{RunQuery, preview_undo_run};

/// The agent makes a page called `title` in the project of its issue; the page as its person
/// reads it.
async fn page_by_agent(world: &World, given: &Handed, title: &str) -> Result<DocumentView, String> {
    used(
        world,
        &given.key,
        "create_page",
        json!({
            "project": given.project.to_string(),
            "title": title,
            "text": "Written in the attempt.",
            "issue": given.issue.to_string(),
        }),
    )
    .await
    .map_err(|error| error.to_string())?;
    let made = world
        .store
        .read(|state| {
            state
                .documents
                .iter()
                .find(|each| each.name == title)
                .cloned()
        })
        .ok_or("the page is stored")?;
    page_now(world, given, &made.address.to_string()).await
}

/// The page at `address` as the person of the agent reads it now.
async fn page_now(world: &World, given: &Handed, address: &str) -> Result<DocumentView, String> {
    Ok(document(
        &world.ctx(),
        DocumentQuery {
            session_token: given.team.session_token.clone(),
            project: given.project.to_string(),
            entry: address.to_owned(),
        },
    )
    .await
    .map_err(|error| error.to_string())?
    .into_value())
}

/// The run of the attempt of the agent.
fn run_of(world: &World, given: &Handed) -> Result<bb_core::id::RunId, String> {
    world
        .store
        .lock()
        .state
        .many_changes_runs
        .iter()
        .find(|run| run.agent == Some(given.agent))
        .map(|run| run.id)
        .ok_or_else(|| "the attempt has a run".to_owned())
}

#[tokio::test]
async fn doc_09_an_agent_makes_a_page_only_in_its_running_attempt_and_it_is_marked() -> Outcome {
    let world = World::with_ai_apps_and_agents().await?;
    let given = handed_title(&world).await?;
    // Without naming the issue it works on, the agent makes nothing.
    let unnamed = used(
        &world,
        &given.key,
        "create_page",
        json!({"project": given.project.to_string(), "title": "Loose", "text": "x"}),
    )
    .await;
    assert!(refused(&unnamed.unwrap_err(), ErrorCode::InvalidRequest));
    let page = page_by_agent(&world, &given, "Agent notes").await?;
    assert_eq!(
        page.written_by.map(|mark| mark.kind),
        Some(WrittenBy::Agent)
    );
    Ok(())
}

#[tokio::test]
async fn doc_09_undo_my_run_deletes_the_page_an_agent_made_and_names_one_changed_since() -> Outcome
{
    let world = World::with_ai_apps_and_agents().await?;
    let given = handed_title(&world).await?;
    switched(&world, &given.team.session_token, given.agent, may_undo()).await?;
    let made = page_by_agent(&world, &given, "Agent notes").await?;
    let changed = page_by_agent(&world, &given, "Agent plan").await?;
    // The person renames the second page: it is theirs now too.
    change_document(
        &world.ctx(),
        ChangeDocument {
            session_token: given.team.session_token.clone(),
            project: given.project.to_string(),
            entry: changed.id.to_string(),
            version: changed.version,
            name: Some("Our plan".to_owned()),
            folder: None,
            fields: std::collections::BTreeMap::new(),
        },
    )
    .await?;
    let asked = previewed(&world, &given.key, "undo_my_run", undo_input(&given)).await?;
    assert!(asked.text.contains("goes_back: 1"), "{}", asked.text);
    assert!(asked.text.contains("stays: 1"), "{}", asked.text);
    // The person reads which page stays, by its name of now.
    let preview = preview_undo_run(
        &world.ctx(),
        RunQuery {
            session_token: given.team.session_token.clone(),
            run: run_of(&world, &given)?,
        },
    )
    .await?
    .into_value();
    let stays = preview.skips.first().ok_or("a page stays")?;
    assert_eq!(stays.kind, UndoSkipKind::ChangedSince);
    assert_eq!(
        stays.document.as_ref().map(|line| line.name.as_str()),
        Some("Our plan")
    );
    let done = used(&world, &given.key, "undo_my_run", undo_input(&given)).await?;
    assert!(done.text.contains("goes_back: 1"), "{}", done.text);
    assert!(
        page_now(&world, &given, &made.id.to_string())
            .await?
            .in_trash
    );
    assert!(
        !page_now(&world, &given, &changed.id.to_string())
            .await?
            .in_trash
    );
    Ok(())
}

#[tokio::test]
async fn ai_38_the_preview_of_undo_my_run_judges_every_change_as_the_undo_does() -> Outcome {
    let world = World::with_ai_apps_and_agents().await?;
    let given = handed_title(&world).await?;
    switched(&world, &given.team.session_token, given.agent, may_undo()).await?;
    let made = page_by_agent(&world, &given, "Agent notes").await?;
    // The person deletes the page: no member the run wrote changed, but the undo cannot delete it
    // again. The preview judges it as the undo does, so it does not count it.
    delete_document(
        &world.ctx(),
        DeleteDocument {
            session_token: given.team.session_token.clone(),
            project: given.project.to_string(),
            entry: made.id.to_string(),
        },
    )
    .await?;
    let asked = previewed(&world, &given.key, "undo_my_run", undo_input(&given)).await?;
    let done = used(&world, &given.key, "undo_my_run", undo_input(&given)).await?;
    assert!(asked.text.contains("goes_back: 0"), "{}", asked.text);
    assert!(done.text.contains("goes_back: 0"), "{}", done.text);
    let preview = preview_undo_run(
        &world.ctx(),
        RunQuery {
            session_token: given.team.session_token.clone(),
            run: run_of(&world, &given)?,
        },
    )
    .await?
    .into_value();
    assert_eq!(preview.goes_back, 0);
    assert_eq!(
        preview
            .skips
            .iter()
            .map(|skip| skip.kind)
            .collect::<Vec<_>>(),
        [UndoSkipKind::Gone]
    );
    Ok(())
}

#[tokio::test]
async fn ai_38_the_newer_preview_of_an_undo_out_of_date_is_judged_too() -> Outcome {
    let world = World::with_ai_apps_and_agents().await?;
    let given = handed_title(&world).await?;
    let made = page_by_agent(&world, &given, "Agent notes").await?;
    delete_document(
        &world.ctx(),
        DeleteDocument {
            session_token: given.team.session_token.clone(),
            project: given.project.to_string(),
            entry: made.id.to_string(),
        },
    )
    .await?;
    // An undo with a version nobody was shown writes nothing and answers the newer preview, which
    // does not count the page the undo could not take back.
    let answered = crate::runs::undo_run(
        &world.ctx(),
        crate::runs::UndoRun {
            session_token: given.team.session_token.clone(),
            run: run_of(&world, &given)?,
            version: bb_core::run::UndoVersion(String::new()),
        },
    )
    .await?
    .into_value();
    assert!(answered.changed_since_preview);
    assert_eq!(answered.goes_back, 0);
    assert_eq!(
        answered
            .skips
            .iter()
            .map(|skip| skip.kind)
            .collect::<Vec<_>>(),
        [UndoSkipKind::Gone]
    );
    Ok(())
}
