//! The trash is read only as far as its page reaches (DOC-08): a page of a few entries asks the database for those and
//! one more, never for the whole trash, whatever else the trash holds.

use bb_core::document::EntryKind;
use bb_core::paging::read_len;

use super::scenarios::{a_project, text, token};
use super::scenarios_documents::an_entry;
use super::world::World;
use crate::documents::{DeleteDocument, TrashQuery, delete_document, documents_trash};

#[tokio::test]
async fn doc_08_a_page_of_the_trash_reads_the_page_and_one_more_and_not_the_whole_trash()
-> Result<(), String> {
    let world = World::new().await?;
    let project = a_project(&world, "ACME").await?;
    for number in 0..12 {
        let page = an_entry(&world, project, EntryKind::Page, &format!("Page {number}")).await?;
        delete_document(
            &world.ctx(),
            DeleteDocument {
                session_token: token(&world),
                project: project.to_string(),
                entry: page.id.to_string(),
            },
        )
        .await
        .map_err(text)?;
    }
    let (start, limit) = (2_usize, 3_u32);
    let page = documents_trash(
        &world.ctx(),
        TrashQuery {
            session_token: token(&world),
            project: project.to_string(),
            cursor: Some(start.to_string()),
            limit,
        },
    )
    .await
    .map_err(text)?
    .into_value();
    assert_eq!(page.items.len(), 3);
    let asked = world.store.read(|state| {
        state
            .trash_reads
            .lock()
            .map(|reads| reads.clone())
            .unwrap_or_default()
    });
    let reach = read_len(start + usize::try_from(limit).map_err(text)?);
    assert!(!asked.is_empty());
    assert!(
        asked.iter().all(|rows| *rows == reach),
        "the reads asked for {asked:?} rows, the page reaches {reach}"
    );
    Ok(())
}
