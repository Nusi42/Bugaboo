//! The tools of documents (DOC-09, AI-03, AI-05, AI-21, COMP-09): `get_document` and `create_page`
//! read and make through the one rule of sight as AI, so a restricted folder kept from AI and a
//! project kept from AI are never given to a tool, whoever calls; a page made by a tool carries the
//! mark of how it was written. `search_documents` runs on both databases (`bb-server`), because the
//! fake store finds no words.

use bb_core::ErrorCode;
use bb_core::ai::{DOCUMENT_TEXT_CHARS_MAX, Tool, ToolCaller, ToolEffect};
use bb_core::document::EntryKind;
use bb_core::id::ProjectId;
use bb_core::mark::WrittenBy;
use serde_json::{Value, json};

use super::ai_tools::{call, mark, read, without_nonces};
use super::scenarios::{a_group, a_project, text, token};
use super::world::{Outcome, World};
use crate::ai::NeverSentTarget;
use crate::ai::context::only_inside_a_fence;
use crate::ai::tools::{ToolMode, call_tool, registry};
use crate::auth::AppError;
use crate::documents::{
    CreateDocument, DocumentQuery, DocumentVersionsQuery, DocumentView, RestrictDocument,
    create_document, document, document_versions, restrict_document,
};
use crate::people::{AddGroupMember, add_group_member};

/// A page called `name` with `text` in the folder at `folder` (none: the top) of `project`.
async fn a_page(
    world: &World,
    project: ProjectId,
    folder: Option<&str>,
    (name, text_of_page): (&str, &str),
) -> Result<DocumentView, String> {
    Ok(create_document(
        &world.ctx(),
        CreateDocument {
            session_token: token(world),
            project: project.to_string(),
            kind: EntryKind::Page,
            name: name.to_owned(),
            folder: folder.map(str::to_owned),
            text: Some(text_of_page.to_owned()),
            note: None,
            ready_made: None,
        },
    )
    .await
    .map_err(text)?
    .into_value())
}

/// A folder of `project` at its top, restricted to a group the administrator is in and kept from
/// AI: the administrator sees it, AI never does.
async fn a_folder_kept_from_ai(world: &World, project: ProjectId) -> Result<DocumentView, String> {
    let folder =
        super::scenarios_documents::an_entry(world, project, EntryKind::Folder, "HR").await?;
    let group = a_group(world, "People team").await?;
    add_group_member(
        &world.ctx(),
        AddGroupMember {
            session_token: token(world),
            group,
            person: world.admin.person.id,
        },
    )
    .await
    .map_err(text)?;
    restrict_document(
        &world.ctx(),
        RestrictDocument {
            session_token: token(world),
            project: project.to_string(),
            entry: folder.id.to_string(),
            version: folder.version,
            groups: vec![group],
            kept_from_ai: true,
        },
    )
    .await
    .map_err(text)?;
    Ok(folder)
}

/// Whether the person sees the document in the app, without AI.
async fn the_person_sees(world: &World, project: &str, entry: &str) -> bool {
    document(
        &world.ctx(),
        DocumentQuery {
            session_token: token(world),
            project: project.to_owned(),
            entry: entry.to_owned(),
        },
    )
    .await
    .is_ok()
}

fn not_found<T: std::fmt::Debug>(answer: &Result<T, AppError>) -> bool {
    matches!(answer, Err(AppError::Refused(ErrorCode::NotFound)))
}

/// What a tool answers as a preview, with the new word of its fences taken out.
async fn preview(world: &World, tool: &str, input: Value) -> Result<String, AppError> {
    let mut query = call(&token(world), tool, input);
    query.mode = ToolMode::Preview;
    Ok(without_nonces(
        &call_tool(&world.ctx(), query).await?.into_value().text,
    ))
}

#[tokio::test]
async fn doc_09_a_restricted_folder_kept_from_ai_is_never_given_to_a_tool() -> Outcome {
    let world = World::new().await?;
    let project = a_project(&world, "WEB").await?;
    let folder = a_folder_kept_from_ai(&world, project).await?;
    let folder_id = folder.id.to_string();
    let page = a_page(&world, project, Some(&folder_id), ("Salaries", "Private")).await?;
    let page_id = page.id.to_string();
    // The person sees both in the app.
    assert!(the_person_sees(&world, "WEB", &page_id).await);
    assert!(the_person_sees(&world, "WEB", &folder_id).await);
    let admin = token(&world);
    for caller in [ToolCaller::Assistant, ToolCaller::AiApp] {
        // One context for the tool and for what the person reads right after it in the request.
        let ctx = world.ctx();
        let mut query = call(
            &admin,
            "get_document",
            json!({"project": "WEB", "document": page_id}),
        );
        query.caller = caller;
        let answer = call_tool(&ctx, query).await;
        assert!(not_found(&answer), "{caller:?}: {answer:?}");
        // Nothing can be made inside it either.
        let mut made = call(
            &admin,
            "create_page",
            json!({"project": "WEB", "folder": folder_id, "title": "Bonus", "text": "x"}),
        );
        made.caller = caller;
        made.mode = ToolMode::Preview;
        let made = call_tool(&ctx, made).await;
        assert!(not_found(&made), "{caller:?}: {made:?}");
        // Once the tool returned, the same request reads as the person again.
        let read = document(
            &ctx,
            DocumentQuery {
                session_token: admin.clone(),
                project: "WEB".to_owned(),
                entry: page_id.clone(),
            },
        )
        .await;
        assert!(read.is_ok(), "{caller:?}: {read:?}");
    }
    Ok(())
}

#[tokio::test]
async fn doc_09_a_project_kept_from_ai_gives_no_document_to_a_tool() -> Outcome {
    let world = World::new().await?;
    let project = a_project(&world, "WEB").await?;
    let page = a_page(&world, project, None, ("Runbook", "Restart it")).await?;
    mark(&world, NeverSentTarget::Project("WEB".to_owned())).await?;
    let admin = token(&world);
    let answer = read(
        &world,
        &admin,
        "get_document",
        json!({"project": "WEB", "document": page.id.to_string()}),
    )
    .await;
    assert!(not_found(&answer), "{answer:?}");
    let made = preview(
        &world,
        "create_page",
        json!({"project": "WEB", "title": "New", "text": "x"}),
    )
    .await;
    assert!(not_found(&made), "{made:?}");
    Ok(())
}

#[tokio::test]
async fn doc_09_get_document_gives_the_newest_version_or_one_by_number_within_its_size() -> Outcome
{
    let world = World::new().await?;
    let project = a_project(&world, "WEB").await?;
    let long = "a".repeat(DOCUMENT_TEXT_CHARS_MAX + 10);
    let page = a_page(&world, project, None, ("Release checklist", &long)).await?;
    super::scenarios_documents::a_saved_page(&world, project, &page, "Tag the release.").await?;
    let admin = token(&world);
    let id = page.id.to_string();
    let newest = read(
        &world,
        &admin,
        "get_document",
        json!({"project": "WEB", "document": id}),
    )
    .await?;
    assert!(only_inside_a_fence(&newest, "Tag the release."), "{newest}");
    assert!(newest.contains("version: 2"), "{newest}");
    assert!(newest.contains("text_cut: false"), "{newest}");
    assert!(newest.contains("/p/WEB/docs/"), "{newest}");
    let first = read(
        &world,
        &admin,
        "get_document",
        json!({"project": "WEB", "document": id, "version": 1}),
    )
    .await?;
    // The first version is cut at the named size, and the answer says so.
    assert!(
        first.contains(&"a".repeat(DOCUMENT_TEXT_CHARS_MAX)),
        "too short"
    );
    assert!(
        !first.contains(&"a".repeat(DOCUMENT_TEXT_CHARS_MAX + 1)),
        "not cut"
    );
    assert!(first.contains("text_cut: true"), "{first}");
    let missing = read(
        &world,
        &admin,
        "get_document",
        json!({"project": "WEB", "document": id, "version": 7}),
    )
    .await;
    assert!(not_found(&missing), "{missing:?}");
    Ok(())
}

#[tokio::test]
async fn ai_21_preview_create_page_shows_the_folder_the_title_and_the_page_and_makes_nothing()
-> Outcome {
    let world = World::new().await?;
    let project = a_project(&world, "WEB").await?;
    let folder =
        super::scenarios_documents::an_entry(&world, project, EntryKind::Folder, "Specs").await?;
    let pages = world.store.read(|state| state.documents.len());
    let shown = preview(
        &world,
        "create_page",
        json!({
            "project": "WEB",
            "folder": folder.id.to_string(),
            "title": "Login flow",
            "text": "# Login flow\n\nSee WEB-1.",
        }),
    )
    .await?;
    assert!(only_inside_a_fence(&shown, "Specs"), "{shown}");
    assert!(only_inside_a_fence(&shown, "Login flow"), "{shown}");
    assert!(shown.contains("See WEB-1."), "{shown}");
    assert_eq!(world.store.read(|state| state.documents.len()), pages);
    // The same refusals as the use case: a folder that is not there.
    let missing = preview(
        &world,
        "create_page",
        json!({"project": "WEB", "folder": "nothere", "title": "x", "text": "x"}),
    )
    .await;
    assert!(not_found(&missing), "{missing:?}");
    Ok(())
}

#[tokio::test]
async fn doc_09_a_page_made_by_ai_is_marked_written_with_the_assistant() -> Outcome {
    let world = World::new().await?;
    let project = a_project(&world, "WEB").await?;
    let mut query = call(
        &token(&world),
        "create_page",
        json!({"project": "WEB", "title": "Release checklist", "text": "1. Tag it."}),
    );
    query.mode = ToolMode::Apply;
    let answer = call_tool(&world.ctx(), query).await?.into_value();
    assert!(answer.text.contains("/p/WEB/docs/"), "{}", answer.text);
    let made = world
        .store
        .read(|state| state.documents.last().cloned())
        .ok_or("no page was made")?;
    let view = document(
        &world.ctx(),
        DocumentQuery {
            session_token: token(&world),
            project: project.to_string(),
            entry: made.address.to_string(),
        },
    )
    .await?
    .into_value();
    assert_eq!(
        view.written_by.map(|mark| mark.kind),
        Some(WrittenBy::Assistant)
    );
    let versions = document_versions(
        &world.ctx(),
        DocumentVersionsQuery {
            session_token: token(&world),
            project: project.to_string(),
            document: made.address.to_string(),
            cursor: None,
            limit: 10,
        },
    )
    .await?
    .into_value();
    let first = versions.items.first().ok_or("no version")?;
    assert_eq!(
        first.written_by.as_ref().map(|mark| mark.kind),
        Some(WrittenBy::Assistant)
    );
    // A page a person makes carries no mark.
    let by_hand = a_page(&world, project, None, ("Notes", "mine")).await?;
    assert!(by_hand.written_by.is_none());
    Ok(())
}

#[test]
fn doc_09_no_tool_changes_or_deletes_an_existing_document() {
    // The use cases that change, move, lock, restrict or delete a document that exists.
    const CHANGES_OF_DOCUMENTS: &[&str] = &[
        "change_document",
        "delete_document",
        "restore_document",
        "save_page",
        "restore_version",
        "delete_version",
        "restrict_document",
        "lock_file",
        "unlock_file",
        "ask_to_finish_file",
        "start_document_upload",
        "finish_document_upload",
        "link_document",
        "unlink_document",
    ];
    let tools = registry::<super::fake::FakeStore>();
    for spec in &tools {
        assert!(
            !CHANGES_OF_DOCUMENTS.contains(&spec.use_case),
            "{} runs {}",
            spec.name(),
            spec.use_case
        );
    }
    let of_documents: Vec<(Tool, ToolEffect)> = tools
        .iter()
        .filter(|spec| {
            matches!(
                spec.tool,
                Tool::SearchDocuments | Tool::GetDocument | Tool::CreatePage
            )
        })
        .map(|spec| (spec.tool, spec.effect()))
        .collect();
    assert_eq!(
        of_documents,
        [
            (Tool::SearchDocuments, ToolEffect::Reads),
            (Tool::GetDocument, ToolEffect::Reads),
            (Tool::CreatePage, ToolEffect::Changes),
        ]
    );
}

/// The files of the program below `folder` (the tests left out) that hold `needle`, by their path
/// from the source folder.
fn files_holding(folder: &std::path::Path, needle: &str, found: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "tests") {
                files_holding(&path, needle, found);
            }
        } else if std::fs::read_to_string(&path).is_ok_and(|text| text.contains(needle)) {
            let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
            let shown = path.strip_prefix(&source).unwrap_or(&path);
            found.push(shown.to_string_lossy().replace('\\', "/"));
        }
    }
}

#[test]
fn doc_09_only_a_tool_call_makes_a_request_read_documents_as_ai() {
    // The mark is set in one place, the call of a tool, and read in one place, the decision of the
    // reader of documents; nothing else of the program reaches either.
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for (needle, home) in [
        (".read_for_ai(", ["ai/tools/call.rs"]),
        (".reads_for_ai()", ["documents/place.rs"]),
    ] {
        let mut found = Vec::new();
        files_holding(&source, needle, &mut found);
        assert_eq!(found, home, "{needle}");
    }
}

#[tokio::test]
async fn doc_09_a_read_names_the_page_the_answer_of_the_assistant_lists() -> Outcome {
    let world = World::new().await?;
    let project = a_project(&world, "WEB").await?;
    let page = a_page(&world, project, None, ("Release checklist", "Tag it.")).await?;
    let answer = call_tool(
        &world.ctx(),
        call(
            &token(&world),
            "get_document",
            json!({"project": "WEB", "document": page.id.to_string()}),
        ),
    )
    .await?
    .into_value();
    let named: Vec<(String, bool)> = answer
        .documents
        .iter()
        .map(|read| (read.name.clone(), read.address.contains("/p/WEB/docs/")))
        .collect();
    assert_eq!(named, [("Release checklist".to_owned(), true)]);
    Ok(())
}

#[tokio::test]
async fn doc_09_a_page_in_the_trash_is_not_there_for_a_tool() -> Outcome {
    use crate::documents::{DeleteDocument, delete_document};

    let world = World::new().await?;
    let project = a_project(&world, "WEB").await?;
    let page = a_page(&world, project, None, ("Old plan", "Gone")).await?;
    delete_document(
        &world.ctx(),
        DeleteDocument {
            session_token: token(&world),
            project: project.to_string(),
            entry: page.id.to_string(),
        },
    )
    .await?;
    let answer = read(
        &world,
        &token(&world),
        "get_document",
        json!({"project": "WEB", "document": page.id.to_string()}),
    )
    .await;
    assert!(not_found(&answer), "{answer:?}");
    Ok(())
}

#[tokio::test]
async fn doc_09_an_agent_makes_no_page_in_a_restricted_folder_kept_from_ai() -> Outcome {
    let world = World::with_ai_apps_and_agents().await?;
    let given = super::agent_undo::handed_title(&world).await?;
    let folder = a_folder_kept_from_ai(&world, given.project).await?;
    let made = super::agent_tools::used(
        &world,
        &given.key,
        "create_page",
        json!({
            "project": given.project.to_string(),
            "folder": folder.id.to_string(),
            "title": "Bonus",
            "text": "x",
            "issue": given.issue.to_string(),
        }),
    )
    .await;
    assert!(not_found(&made), "{made:?}");
    Ok(())
}
