//! The scenarios of the document use cases (ADR-0007, M1-F18): the preparation, the call, and how
//! many events the call added. `events.rs` names each use case once and runs them.

use bb_core::document::{EntryKind, PAGE_PART};
use bb_core::edit::EditWhat;
use bb_core::event::RecordKind;
use bb_core::id::{EditorId, ProjectId, UploadId};
use bb_core::technical::TechnicalName;

use super::scenarios::{Added, a_project, measured, text, token};
use super::scenarios_files::{A_FILE, all_parts};
use super::world::World;
use crate::auth::entity;
use crate::documents::{
    ChangeDocument, CreateDocument, DeleteDocument, DeleteVersion, DocumentView, FileLockChange,
    FinishDocumentUpload, RestoreVersion, RestrictDocument, SavePage, StartDocumentUploadQuery,
    ask_to_finish_file, change_document, create_document, delete_document, delete_version,
    finish_document_upload, lock_file, restore_document, restore_version, restrict_document,
    save_page, start_document_upload, unlock_file,
};
use crate::editing::{LockOutcome, TakeLockQuery, take_lock};
use crate::people::{CreateGroup, create_group};

/// A folder or a page of `kind` called `name` at the top of the project's documents.
pub(crate) async fn an_entry(
    world: &World,
    project: ProjectId,
    kind: EntryKind,
    name: &str,
) -> Result<DocumentView, String> {
    Ok(create_document(
        &world.ctx(),
        CreateDocument {
            session_token: token(world),
            project: project.to_string(),
            kind,
            name: name.to_owned(),
            folder: None,
            text: None,
            note: None,
            ready_made: None,
        },
    )
    .await
    .map_err(text)?
    .into_value())
}

/// An upload of a new file at the top of the project's documents, with all its bytes sent.
pub(crate) async fn a_document_upload(
    world: &World,
    project: ProjectId,
    name: &str,
    bytes: &[u8],
) -> Result<UploadId, String> {
    let started = start_document_upload(
        &world.ctx(),
        StartDocumentUploadQuery {
            session_token: token(world),
            project: project.to_string(),
            folder: None,
            document: None,
            name: name.to_owned(),
            size: bytes.len() as u64,
        },
    )
    .await
    .map_err(text)?
    .into_value();
    all_parts(world, started.id, bytes).await
}

pub(crate) async fn create_document_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    measured(
        &world.store,
        create_document(
            &world.ctx(),
            CreateDocument {
                session_token: token(world),
                project: project.to_string(),
                kind: EntryKind::Page,
                name: "Runbook".to_owned(),
                folder: None,
                text: Some("Restart the printer.".to_owned()),
                note: None,
                ready_made: None,
            },
        ),
    )
    .await
}

pub(crate) async fn change_document_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let folder = an_entry(world, project, EntryKind::Folder, "Specs").await?;
    measured(
        &world.store,
        change_document(
            &world.ctx(),
            ChangeDocument {
                session_token: token(world),
                project: project.to_string(),
                entry: folder.id.to_string(),
                version: folder.version,
                name: Some("Specifications".to_owned()),
                folder: None,
                fields: std::collections::BTreeMap::new(),
            },
        ),
    )
    .await
}

pub(crate) async fn delete_document_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let page = an_entry(world, project, EntryKind::Page, "Runbook").await?;
    measured(
        &world.store,
        delete_document(
            &world.ctx(),
            DeleteDocument {
                session_token: token(world),
                project: project.to_string(),
                entry: page.id.to_string(),
            },
        ),
    )
    .await
}

pub(crate) async fn restore_document_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let page = an_entry(world, project, EntryKind::Page, "Runbook").await?;
    let named = || DeleteDocument {
        session_token: token(world),
        project: project.to_string(),
        entry: page.id.to_string(),
    };
    delete_document(&world.ctx(), named()).await.map_err(text)?;
    measured(&world.store, restore_document(&world.ctx(), named())).await
}

pub(crate) async fn restrict_document_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let folder = an_entry(world, project, EntryKind::Folder, "Contracts").await?;
    let group = create_group(
        &world.ctx(),
        CreateGroup {
            session_token: token(world),
            name: "Legal".to_owned(),
        },
    )
    .await
    .map_err(text)?
    .into_value()
    .id;
    measured(
        &world.store,
        restrict_document(
            &world.ctx(),
            RestrictDocument {
                session_token: token(world),
                project: project.to_string(),
                entry: folder.id.to_string(),
                version: folder.version,
                groups: vec![group],
                kept_from_ai: false,
            },
        ),
    )
    .await
}

/// The page saved as a new version with `text`, under an edit lock the administrator takes.
pub(crate) async fn a_saved_page(
    world: &World,
    project: ProjectId,
    page: &DocumentView,
    text_of_page: &str,
) -> Result<DocumentView, String> {
    Ok(save_page(
        &world.ctx(),
        save_of(world, project, page, text_of_page).await?,
    )
    .await
    .map_err(text)?
    .into_value())
}

/// The save of `page` with `text`, with the token of an edit lock the administrator took.
async fn save_of(
    world: &World,
    project: ProjectId,
    page: &DocumentView,
    text_of_page: &str,
) -> Result<SavePage, String> {
    let document = world
        .store
        .read(|state| {
            state
                .documents
                .iter()
                .find(|each| each.address == page.id)
                .map(|each| each.id)
        })
        .ok_or("the page is stored")?;
    let LockOutcome::Taken(lock) = take_lock(
        &world.ctx(),
        TakeLockQuery {
            session_token: token(world),
            what: EditWhat {
                record: entity(RecordKind::Document, document),
                part: TechnicalName::new(PAGE_PART).map_err(text)?,
            },
            editor: EditorId::from_random([5; 16]),
        },
    )
    .await
    .map_err(text)?
    .into_value() else {
        return Err("nobody else is editing the page".to_owned());
    };
    Ok(SavePage {
        session_token: token(world),
        project: project.to_string(),
        document: page.id.to_string(),
        text: text_of_page.to_owned(),
        version: page.version,
        lock_token: lock.token,
        note: Some("Twice now".to_owned()),
    })
}

pub(crate) async fn save_page_scenario(_world: &World) -> Added {
    let world = World::new().await?;
    let project = a_project(&world, "ACME").await?;
    let page = an_entry(&world, project, EntryKind::Page, "Runbook").await?;
    let save = save_of(&world, project, &page, "Restart the printer twice.").await?;
    measured(&world.store, save_page(&world.ctx(), save)).await
}

pub(crate) async fn finish_document_upload_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let upload = a_document_upload(world, project, "jam.txt", A_FILE).await?;
    measured(
        &world.store,
        finish_document_upload(
            &world.ctx(),
            FinishDocumentUpload {
                session_token: token(world),
                upload,
                note: None,
                keep_locked: false,
            },
        ),
    )
    .await
}

/// A file at the top of the project's documents with two versions.
async fn a_file(world: &World, project: ProjectId) -> Result<DocumentView, String> {
    let upload = a_document_upload(world, project, "jam.txt", A_FILE).await?;
    let file = finish_document_upload(
        &world.ctx(),
        FinishDocumentUpload {
            session_token: token(world),
            upload,
            note: None,
            keep_locked: false,
        },
    )
    .await
    .map_err(text)?
    .into_value();
    let again = start_document_upload(
        &world.ctx(),
        StartDocumentUploadQuery {
            session_token: token(world),
            project: project.to_string(),
            folder: None,
            document: Some(file.id.to_string()),
            name: "jam-2.txt".to_owned(),
            size: 4,
        },
    )
    .await
    .map_err(text)?
    .into_value();
    let upload = all_parts(world, again.id, b"jam!").await?;
    Ok(finish_document_upload(
        &world.ctx(),
        FinishDocumentUpload {
            session_token: token(world),
            upload,
            note: None,
            keep_locked: false,
        },
    )
    .await
    .map_err(text)?
    .into_value())
}

/// What a request about the lock of `file` names.
fn the_lock_of(world: &World, project: ProjectId, file: &DocumentView) -> FileLockChange {
    FileLockChange {
        session_token: token(world),
        project: project.to_string(),
        document: file.id.to_string(),
        version: Some(file.version),
    }
}

pub(crate) async fn restore_version_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let file = a_file(world, project).await?;
    measured(
        &world.store,
        restore_version(
            &world.ctx(),
            RestoreVersion {
                session_token: token(world),
                project: project.to_string(),
                document: file.id.to_string(),
                number: 1,
                version: file.version,
                lock_token: None,
                keep_locked: false,
            },
        ),
    )
    .await
}

pub(crate) async fn delete_version_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let file = a_file(world, project).await?;
    measured(
        &world.store,
        delete_version(
            &world.ctx(),
            DeleteVersion {
                session_token: token(world),
                project: project.to_string(),
                document: file.id.to_string(),
                number: 1,
            },
        ),
    )
    .await
}

pub(crate) async fn lock_file_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let file = a_file(world, project).await?;
    measured(
        &world.store,
        lock_file(&world.ctx(), the_lock_of(world, project, &file)),
    )
    .await
}

pub(crate) async fn unlock_file_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let file = a_file(world, project).await?;
    lock_file(&world.ctx(), the_lock_of(world, project, &file))
        .await
        .map_err(text)?;
    measured(
        &world.store,
        unlock_file(&world.ctx(), the_lock_of(world, project, &file)),
    )
    .await
}

pub(crate) async fn ask_to_finish_file_scenario(world: &World) -> Added {
    let project = a_project(world, "ACME").await?;
    let file = a_file(world, project).await?;
    let document = world
        .store
        .read(|state| {
            state
                .documents
                .iter()
                .find(|each| each.address == file.id)
                .map(|each| each.id)
        })
        .ok_or("the file is stored")?;
    let holder = world
        .person("bob@example.test")
        .await
        .map_err(text)?
        .person
        .id;
    world
        .store
        .lock()
        .state
        .file_locks
        .push(bb_core::document::FileLock {
            document,
            holder,
            since: world.ctx().now(),
        });
    measured(
        &world.store,
        ask_to_finish_file(&world.ctx(), the_lock_of(world, project, &file)),
    )
    .await
}
