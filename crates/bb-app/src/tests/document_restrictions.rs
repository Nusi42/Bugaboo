//! Restricting a folder while one of its groups is deleted (DOC-03, ADR-0051, decision 6): the
//! restriction is judged again inside its change, so a group deleted after the request read the
//! groups is no group, and nothing is restricted to it.

use bb_core::ErrorCode;
use bb_core::document::EntryKind;

use super::scenarios::{a_project, text, token};
use super::scenarios_documents::an_entry;
use super::world::World;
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
    let person = world.ctx().actor(&token(&world)).await.map_err(text)?;
    assert_eq!(person.document_reader(), DocumentReader::Person);
    let with = |source: CredentialSource, agent: Option<AgentId>| {
        let mut actor = person.clone();
        actor.key = Some(KeyInUse {
            source,
            narrowing: Narrowing::everything(),
            agent,
        });
        actor.document_reader()
    };
    let key = || CredentialSource::Key(AccessKeyId::from_random([1; 16]));
    assert_eq!(with(key(), None), DocumentReader::Person);
    assert_eq!(
        with(key(), Some(AgentId::from_random([2; 16]))),
        DocumentReader::Ai
    );
    let app = CredentialSource::App {
        grant: GrantId::from_random([3; 16]),
        name: "Claude Code".to_owned(),
    };
    assert_eq!(with(app, None), DocumentReader::Ai);
    Ok(())
}
