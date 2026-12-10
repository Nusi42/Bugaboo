//! Restricting a folder while one of its groups is deleted (DOC-03, ADR-0051, decision 6): the
//! restriction is judged again inside its change, so a group deleted after the request read the
//! groups is no group, and nothing is restricted to it.

use bb_core::ErrorCode;
use bb_core::document::EntryKind;

use super::scenarios::{a_project, text, token};
use super::scenarios_documents::an_entry;
use super::world::{Outcome, World};
use crate::auth::AppError;
use crate::documents::{RestrictDocument, restrict_document};
use crate::people::{CreateGroup, create_group};

#[tokio::test]
async fn doc_03_a_group_deleted_while_a_folder_is_restricted_to_it_is_no_group()
-> Result<(), String> {
    let world = World::new().await?;
    let project = a_project(&world, "ACME").await?;
    let folder = an_entry(&world, project, EntryKind::Folder, "Contracts").await?;
    let group = create_group(
        &world.ctx(),
        CreateGroup {
            session_token: token(&world),
            name: "Legal".to_owned(),
        },
    )
    .await
    .map_err(text)?
    .into_value()
    .id;
    // The use case reads the groups first; another request deletes this one right after.
    world.store.delete_group_after_the_next_read(group);
    let refused = restrict_document(
        &world.ctx(),
        RestrictDocument {
            session_token: token(&world),
            project: project.to_string(),
            entry: folder.id.to_string(),
            version: folder.version,
            groups: vec![group],
            kept_from_ai: false,
        },
    )
    .await;
    assert!(
        matches!(refused, Err(AppError::Refused(ErrorCode::NotFound))),
        "{refused:?}"
    );
    assert!(world.store.read(|state| state.restrictions.is_empty()));
    Ok(())
}

#[tokio::test]
async fn doc_03_an_agent_and_an_ai_app_read_documents_as_ai_and_a_persons_key_does_not()
-> Result<(), String> {
    use bb_core::id::{AccessKeyId, AgentId, GrantId};
    use bb_policy::{DocumentReader, Narrowing};

    use crate::access::{CredentialSource, KeyInUse};

    let world = World::new().await?;
    let ctx = world.ctx();
    let person = ctx.actor(&token(&world)).await.map_err(text)?;
    let reader = async |actor: &crate::access::Actor| {
        ctx.document_reading(actor)
            .await
            .map(|reading| reading.reader())
            .map_err(text)
    };
    assert_eq!(reader(&person).await?, DocumentReader::Person);
    let with = |source: CredentialSource, agent: Option<AgentId>| {
        let mut actor = person.clone();
        actor.key = Some(KeyInUse {
            source,
            narrowing: Narrowing::everything(),
            agent,
        });
        actor
    };
    let key = || CredentialSource::Key(AccessKeyId::from_random([1; 16]));
    assert_eq!(reader(&with(key(), None)).await?, DocumentReader::Person);
    assert_eq!(
        reader(&with(key(), Some(AgentId::from_random([2; 16])))).await?,
        DocumentReader::Ai
    );
    let app = CredentialSource::App {
        grant: GrantId::from_random([3; 16]),
        name: "Claude Code".to_owned(),
    };
    assert_eq!(reader(&with(app, None)).await?, DocumentReader::Ai);
    // While a tool runs, the person's own session reads as AI too, and as the person again after.
    {
        let _for_ai = ctx.read_for_ai(crate::ai::Withheld::default());
        assert_eq!(reader(&person).await?, DocumentReader::Ai);
    }
    assert_eq!(reader(&person).await?, DocumentReader::Person);
    Ok(())
}

#[tokio::test]
async fn doc_09_an_agent_key_on_the_routes_finds_no_document_of_a_project_kept_from_ai() -> Outcome
{
    use super::ai_tools::mark;
    use crate::ai::NeverSentTarget;
    use crate::documents::{
        CreateDocument, DocumentQuery, DocumentsQuery, create_document, document, documents,
    };

    let world = World::with_ai_apps_and_agents().await?;
    let given = super::agent_undo::handed_title(&world).await?;
    let page = create_document(
        &world.ctx(),
        CreateDocument {
            session_token: given.team.session_token.clone(),
            project: given.project.to_string(),
            kind: EntryKind::Page,
            name: "Runbook".to_owned(),
            folder: None,
            text: Some("Restart it".to_owned()),
            note: None,
            ready_made: None,
        },
    )
    .await?
    .into_value();
    let list = || DocumentsQuery {
        session_token: given.key.clone(),
        project: given.project.to_string(),
        folder: None,
        cursor: None,
        limit: 10,
    };
    let read = || DocumentQuery {
        session_token: given.key.clone(),
        project: given.project.to_string(),
        entry: page.id.to_string(),
    };
    // Before the mark the agent reads the page with its own key, on the routes of the API.
    assert!(documents(&world.ctx(), list()).await.is_ok());
    assert!(document(&world.ctx(), read()).await.is_ok());
    mark(&world, NeverSentTarget::Project("WEB".to_owned())).await?;
    let listed = documents(&world.ctx(), list()).await;
    assert!(
        matches!(listed, Err(AppError::Refused(ErrorCode::NotFound))),
        "{listed:?}"
    );
    let opened = document(&world.ctx(), read()).await;
    assert!(
        matches!(opened, Err(AppError::Refused(ErrorCode::NotFound))),
        "{opened:?}"
    );
    Ok(())
}

#[tokio::test]
async fn doc_09_an_agent_key_changes_no_document_on_the_routes() -> Outcome {
    use crate::documents::{
        CreateDocument, DeleteDocument, LinkDocument, create_document, delete_document,
        link_document,
    };

    let world = World::with_ai_apps_and_agents().await?;
    let given = super::agent_undo::handed_title(&world).await?;
    let made = |token: &str| CreateDocument {
        session_token: token.to_owned(),
        project: given.project.to_string(),
        kind: EntryKind::Page,
        name: "Runbook".to_owned(),
        folder: None,
        text: Some("Restart it".to_owned()),
        note: None,
        ready_made: None,
    };
    let page = create_document(&world.ctx(), made(&given.team.session_token))
        .await?
        .into_value();
    // With a running attempt and its person's right to change documents, the key still makes,
    // deletes and links nothing outside a tool call.
    let refused = |answer: &Result<_, AppError>| {
        matches!(answer, Err(AppError::Refused(ErrorCode::Forbidden)))
    };
    let created = create_document(&world.ctx(), made(&given.key)).await;
    assert!(refused(&created.map(drop)), "create");
    let deleted = delete_document(
        &world.ctx(),
        DeleteDocument {
            session_token: given.key.clone(),
            project: given.project.to_string(),
            entry: page.id.to_string(),
        },
    )
    .await;
    assert!(refused(&deleted.map(drop)), "delete");
    let linked = link_document(
        &world.ctx(),
        LinkDocument {
            session_token: given.key.clone(),
            project: given.project.to_string(),
            document: page.id.to_string(),
            issue: given.issue.to_string(),
        },
    )
    .await;
    assert!(refused(&linked.map(drop)), "link");
    Ok(())
}

#[tokio::test]
async fn doc_09_an_agent_key_learns_no_version_of_a_page_kept_from_ai() -> Outcome {
    use super::ai_tools::mark;
    use crate::ai::NeverSentTarget;
    use crate::auth::entity;
    use crate::documents::{CreateDocument, create_document};
    use crate::editing::{CheckVersionsQuery, check_versions};
    use bb_core::event::RecordKind;

    let world = World::with_ai_apps_and_agents().await?;
    let given = super::agent_undo::handed_title(&world).await?;
    create_document(
        &world.ctx(),
        CreateDocument {
            session_token: given.team.session_token.clone(),
            project: given.project.to_string(),
            kind: EntryKind::Page,
            name: "Runbook".to_owned(),
            folder: None,
            text: Some("Restart it".to_owned()),
            note: None,
            ready_made: None,
        },
    )
    .await?;
    let page = world
        .store
        .read(|state| state.documents.last().map(|document| document.id))
        .ok_or("the page is stored")?;
    let version = async || -> Result<Option<i64>, AppError> {
        let answer = check_versions(
            &world.ctx(),
            CheckVersionsQuery {
                session_token: given.key.clone(),
                records: vec![entity(RecordKind::Document, page)],
            },
        )
        .await?
        .into_value();
        Ok(answer.items.first().and_then(|item| item.version))
    };
    assert!(version().await?.is_some());
    mark(&world, NeverSentTarget::Project("WEB".to_owned())).await?;
    // The page is there for the person, not for their agent, which reads as AI.
    assert_eq!(version().await?, None);
    Ok(())
}

#[tokio::test]
async fn doc_09_an_agent_key_ends_no_lock_of_its_person_on_the_routes() -> Outcome {
    use super::scenarios_documents::a_document_upload;
    use super::scenarios_files::A_FILE;
    use crate::documents::{
        FileLockChange, FinishDocumentUpload, finish_document_upload, lock_file, unlock_file,
    };

    let world = World::with_ai_apps_and_agents().await?;
    let given = super::agent_undo::handed_title(&world).await?;
    let upload = a_document_upload(&world, given.project, "jam.txt", A_FILE).await?;
    let file = finish_document_upload(
        &world.ctx(),
        FinishDocumentUpload {
            session_token: token(&world),
            upload,
            note: None,
            keep_locked: false,
        },
    )
    .await?
    .into_value();
    let change = |token: &str| FileLockChange {
        session_token: token.to_owned(),
        project: given.project.to_string(),
        document: file.id.to_string(),
        version: Some(file.version),
    };
    lock_file(&world.ctx(), change(&given.team.session_token)).await?;
    // The lock is the agent's own person's, which needs no right of somebody else's lock: the key
    // still ends it only inside a tool call, and there is no tool for it.
    let ended = unlock_file(&world.ctx(), change(&given.key)).await;
    assert!(
        matches!(ended, Err(AppError::Refused(ErrorCode::Forbidden))),
        "unlock"
    );
    unlock_file(&world.ctx(), change(&given.team.session_token)).await?;
    Ok(())
}
