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
