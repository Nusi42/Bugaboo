//! Making folders and pages, renaming and moving them inside their project, deleting them into the
//! trash and taking them out again (DOC-01, DOC-08, ADR-0051, decisions 1 and 11). Each is an event
//! of the folder or document (ARCH-EVENTS) on the version the person looked at (ARCH-VERSIONED).
//!
//! What the tree must keep is judged again inside the change, after the lock of the project's
//! documents (`spot.rs`): a name used once among siblings, the most children of a folder, the most
//! documents of a project, and no folder inside itself. Two people at the same moment cannot both
//! pass.

use bb_core::ErrorCode;
use bb_core::document::{
    Document, DocumentAddress, DocumentVersion, EntryKind, Folder, clean_change_note,
    clean_document_name, folders_inside, is_inside,
};
use bb_core::event::FieldChange;
use bb_core::files::PreviewStatus;
use bb_core::given::SetTo;
use bb_core::id::{DocumentId, DocumentVersionId, FolderId};
use bb_core::version::{FIRST_VERSION, Version, counted_up, next};
use bb_policy::{Authorized, Permission, Place};
use jiff::Timestamp;
use serde_json::json;

use super::place::{Entry, not_found};
use super::spot::{Own, Spot, room_for_a_document};
use super::types::{ChangeDocument, CreateDocument, DeleteDocument, DocumentView};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, by, internal, set_to};
use crate::event_members::difference;
use crate::projects::Why;

/// The names of the members of a folder or a document in its events: defined once, here.
pub(crate) mod member {
    pub(crate) const PROJECT: &str = "project";
    pub(crate) const ADDRESS: &str = "address";
    pub(crate) const KIND: &str = "kind";
    pub(crate) const NAME: &str = "name";
    /// The folder it sits in (for a folder: the folder above it).
    pub(crate) const FOLDER: &str = "folder";
    pub(crate) const DELETED_AT: &str = "deleted-at";
    /// The text of a new version of a page.
    pub(crate) const TEXT: &str = "text";
    /// The *Change note* of a new version.
    pub(crate) const NOTE: &str = "note";
    /// The stored file of a new version of a file, by its hash.
    pub(crate) const FILE: &str = "file";
    /// The name a new version of a file was uploaded with.
    pub(crate) const FILE_NAME: &str = "file-name";
}

/// How often a new address is drawn when the one drawn is taken in the project.
const ADDRESS_TRIES: usize = 8;

/// The value of a folder in an event: its ID, or nothing for the top.
fn folder_value(folder: Option<FolderId>) -> serde_json::Value {
    json!(folder.map(|id| id.to_string()))
}

/// A *Change note* as it is kept, or `request.invalid`.
pub(crate) fn note_of(sent: Option<&str>) -> Result<Option<String>, AppError> {
    clean_change_note(sent).map_err(|_| AppError::Refused(ErrorCode::InvalidRequest))
}

/// The members of the event of a new version: its text or its file, and its note.
pub(crate) fn version_changes(version: &DocumentVersion, before: Option<&str>) -> Vec<FieldChange> {
    let mut changes = Vec::new();
    if let Some(text) = &version.text {
        changes.push(FieldChange {
            field: member::TEXT.to_owned(),
            before: before.map(|text| json!(text)),
            after: Some(json!(text)),
        });
    }
    if let (Some(file), Some(name)) = (version.file, &version.file_name) {
        changes.push(set_to(
            member::FILE,
            json!(bb_core::hex::encode(file.as_bytes())),
        ));
        changes.push(set_to(member::FILE_NAME, json!(name)));
    }
    changes.extend(
        version
            .note
            .as_ref()
            .map(|note| set_to(member::NOTE, json!(note))),
    );
    changes
}

impl<S: AuthStore> Ctx<'_, S> {
    /// A random address that no folder or document of the project has.
    pub(crate) async fn free_address(
        &self,
        project: bb_core::id::ProjectId,
    ) -> Result<DocumentAddress, AppError> {
        for _ in 0..ADDRESS_TRIES {
            let address =
                DocumentAddress::from_random(bb_core::id::IdSource::random(&mut self.ids()));
            let taken = self
                .store()
                .address_taken(project, address.clone())
                .await
                .map_err(|error| internal::<S>(&error))?;
            if !taken {
                return Ok(address);
            }
        }
        Err(AppError::Internal(
            "no free address of a document was drawn".to_owned(),
        ))
    }
}

/// The new folder or page, with the first version of a page.
struct Made {
    entry: Entry,
    version: Option<DocumentVersion>,
}

/// Makes a folder or a page in a folder of a project or at its top. A page may start with a text,
/// which is its first version.
///
/// # Errors
/// `resource.not-found` for a project the person does not see or a folder that is not one of the
/// project (or is in the trash), `access.forbidden` without *See documents* and *Change documents*
/// there, `request.invalid` for a name that cannot be one, a file (it comes by an upload), a text or
/// note for a folder, `document.name-taken`, `document.folder-full`, `document.too-many`.
pub async fn create_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: CreateDocument,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (project, held) = ctx
        .documents_of(&actor, &input.project, Some(Permission::ChangeDocuments))
        .await?;
    let name = clean_document_name(&input.name).ok_or(ErrorCode::InvalidRequest)?;
    let folder = ctx
        .folder_named(project.id, input.folder.as_deref())
        .await?
        .map(|folder| folder.id);
    let address = ctx.free_address(project.id).await?;
    let now = ctx.now();
    let mut ids = ctx.ids();
    let failed = |error: bb_core::id::IdError| AppError::Internal(error.to_string());
    let made = match input.kind {
        EntryKind::Folder => {
            if input.text.is_some() || input.note.is_some() {
                return Err(ErrorCode::InvalidRequest.into());
            }
            Made {
                entry: Entry::Folder(Folder {
                    id: FolderId::generate(&mut ids).map_err(failed)?,
                    address,
                    project: project.id,
                    parent: folder,
                    name,
                    made_by: actor.person.id,
                    made_at: now,
                    changed_by: actor.person.id,
                    changed_at: now,
                    deleted_at: None,
                    deleted_with: None,
                    version: FIRST_VERSION,
                }),
                version: None,
            }
        }
        EntryKind::Page => {
            let text = super::page::page_text(input.text.as_deref().unwrap_or_default())?;
            let document = Document {
                id: DocumentId::generate(&mut ids).map_err(failed)?,
                address,
                project: project.id,
                folder,
                kind: EntryKind::Page,
                name,
                made_by: actor.person.id,
                made_at: now,
                changed_by: actor.person.id,
                changed_at: now,
                deleted_at: None,
                deleted_with: None,
                version: FIRST_VERSION,
            };
            let version = DocumentVersion {
                id: DocumentVersionId::generate(&mut ids).map_err(failed)?,
                document: document.id,
                record_version: FIRST_VERSION,
                author: actor.person.id,
                saved_at: now,
                note: note_of(input.note.as_deref())?,
                text: Some(text),
                file: None,
                file_name: None,
                preview: PreviewStatus::Without,
            };
            Made {
                entry: Entry::Document(document),
                version: Some(version),
            }
        }
        EntryKind::File => return Err(ErrorCode::InvalidRequest.into()),
    };
    drop(ids);
    let mut changes = vec![
        set_to(member::PROJECT, json!(project.id.to_string())),
        set_to(member::ADDRESS, json!(made_address(&made.entry))),
        set_to(member::KIND, json!(kind_of(&made.entry).code())),
        set_to(member::NAME, json!(made.entry.name())),
        set_to(member::FOLDER, folder_value(made.entry.parent())),
    ];
    changes.extend(
        made.version
            .iter()
            .flat_map(|first| version_changes(first, None)),
    );
    let event = ctx.event(by(actor.person.id), made.entry.record(), changes)?;
    let spot = Spot {
        project: project.id,
        folder,
        name: made.entry.name().to_owned(),
        own: None,
        joins: true,
    };
    let (why, stored) = (Why::default(), (made.entry.clone(), made.version.clone()));
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_documents(transaction, spot.project).await?;
                spot.judge::<S>(transaction, &stopped).await?;
                match &stored.0 {
                    Entry::Folder(folder) => S::insert_folder(transaction, folder).await,
                    Entry::Document(document) => {
                        room_for_a_document::<S>(transaction, spot.project, &stopped).await?;
                        S::insert_document(transaction, document).await?;
                        match &stored.1 {
                            Some(first) => S::insert_document_version(transaction, first).await,
                            None => Ok(()),
                        }
                    }
                }
            })
        })
        .await
        .map_err(|error| why.said_or_failed::<S>(&error))?;
    let view = ctx
        .document_view(&actor, &held, &project, &made.entry)
        .await?;
    Ok(held.authorize(view))
}

/// The address of an entry.
fn made_address(entry: &Entry) -> String {
    match entry {
        Entry::Folder(folder) => folder.address.to_string(),
        Entry::Document(document) => document.address.to_string(),
    }
}

/// What an entry is.
pub(crate) const fn kind_of(entry: &Entry) -> EntryKind {
    match entry {
        Entry::Folder(_) => EntryKind::Folder,
        Entry::Document(document) => document.kind,
    }
}

/// The entry as a change leaves it: its name, its folder, whether and when it is in the trash, who
/// changed it, and its next version.
fn changed_entry(
    current: &Entry,
    name: String,
    folder: Option<FolderId>,
    deleted_at: Option<Timestamp>,
    actor: &Actor,
    now: Timestamp,
) -> Entry {
    match current {
        Entry::Folder(folder_now) => Entry::Folder(Folder {
            name,
            parent: folder,
            deleted_at,
            changed_by: actor.person.id,
            changed_at: now,
            version: next(folder_now.version),
            ..folder_now.clone()
        }),
        Entry::Document(document) => Entry::Document(Document {
            name,
            folder,
            deleted_at,
            changed_by: actor.person.id,
            changed_at: now,
            version: next(document.version),
            ..document.clone()
        }),
    }
}

/// Writes the entry on the version it had; `false` when it was changed since.
async fn update_entry<S: AuthStore>(
    transaction: &mut S::Transaction,
    entry: &Entry,
    version: i64,
) -> Result<bool, S::Error> {
    match entry {
        Entry::Folder(folder) => S::update_folder(transaction, folder, Version::new(version)).await,
        Entry::Document(document) => {
            S::update_document(transaction, document, Version::new(version)).await
        }
    }
}

/// Renames a folder or a document, or moves it to another folder of its project or to the top.
/// Its address stays, so every link keeps working (ADR-0051, decision 2).
///
/// # Errors
/// `resource.not-found` for a project the person does not see, an address that names nothing
/// outside the trash, or a folder to move to that is not there; `access.forbidden` without *See
/// documents* and *Change documents*; `request.invalid` when nothing is asked or for a name that
/// cannot be one; `document.name-taken`, `document.folder-full`, `document.into-itself`, and
/// `edit.version-changed` when somebody changed it since it was looked at.
pub async fn change_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ChangeDocument,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (project, held) = ctx
        .documents_of(&actor, &input.project, Some(Permission::ChangeDocuments))
        .await?;
    let current = ctx.entry_at(project.id, &input.entry).await?;
    if current.in_trash() {
        return Err(not_found());
    }
    if input.name.is_none() && input.folder.is_none() {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let record = current.record();
    let place = Place::Project(project.id);
    if current.version() != input.version {
        return Err(AppError::stale(record, place, actor.person.id));
    }
    let name = match input.name.as_deref() {
        Some(name) => clean_document_name(name).ok_or(ErrorCode::InvalidRequest)?,
        None => current.name().to_owned(),
    };
    let folder = match &input.folder {
        None => current.parent(),
        Some(SetTo::Nothing) => None,
        Some(SetTo::Value(address)) => ctx
            .folder_named(project.id, Some(address))
            .await?
            .map(|folder| folder.id),
    };
    let changes: Vec<FieldChange> = [
        difference(member::NAME, json!(current.name()), json!(name)),
        difference(
            member::FOLDER,
            folder_value(current.parent()),
            folder_value(folder),
        ),
    ]
    .into_iter()
    .flatten()
    .chain(std::iter::once(counted_up(current.version())))
    .collect();
    if changes.len() == 1 {
        let view = ctx.document_view(&actor, &held, &project, &current).await?;
        return Ok(held.authorize(view));
    }
    let after = changed_entry(&current, name, folder, None, &actor, ctx.now());
    let event = ctx.event(by(actor.person.id), record.clone(), changes)?;
    let spot = Spot {
        project: project.id,
        folder,
        name: after.name().to_owned(),
        own: Some(Own::of(&current)),
        joins: folder != current.parent(),
    };
    let (why, written, version) = (Why::default(), after.clone(), current.version());
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_documents(transaction, spot.project).await?;
                if let Entry::Folder(moved) = &written
                    && spot.joins
                {
                    let tree = S::folder_tree_in(transaction, spot.project).await?;
                    if is_inside(&tree, moved.id, spot.folder) {
                        return Err(stopped.stop::<S>(ErrorCode::DocumentIntoItself));
                    }
                }
                spot.judge::<S>(transaction, &stopped).await?;
                if update_entry::<S>(transaction, &written, version).await? {
                    Ok(())
                } else {
                    Err(stopped.stop::<S>(ErrorCode::VersionChanged))
                }
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::VersionChanged).about(
                &record,
                place,
                actor.person.id,
            )
        })?;
    let view = ctx.document_view(&actor, &held, &project, &after).await?;
    Ok(held.authorize(view))
}

/// Puts a folder with everything in it, or a document, into the trash in one change; *Undo*
/// ([`restore_document`]) takes it out again (ADR-0051, decision 11).
///
/// # Errors
/// `resource.not-found` for a project the person does not see or an address that names nothing
/// outside the trash, `access.forbidden` without *See documents* and *Delete documents*,
/// `edit.version-changed` when it was changed meanwhile.
pub async fn delete_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DeleteDocument,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (project, held) = ctx
        .documents_of(&actor, &input.project, Some(Permission::DeleteDocuments))
        .await?;
    let current = ctx.entry_at(project.id, &input.entry).await?;
    if current.in_trash() {
        return Err(not_found());
    }
    let now = ctx.now();
    let after = changed_entry(
        &current,
        current.name().to_owned(),
        current.parent(),
        Some(now),
        &actor,
        now,
    );
    let record = current.record();
    let place = Place::Project(project.id);
    let event = ctx.event(
        by(actor.person.id),
        record.clone(),
        vec![
            set_to(member::DELETED_AT, json!(now.to_string())),
            counted_up(current.version()),
        ],
    )?;
    let (why, written, version) = (Why::default(), after.clone(), current.version());
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                let project = written.project();
                S::lock_documents(transaction, project).await?;
                if !update_entry::<S>(transaction, &written, version).await? {
                    return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                }
                if let Entry::Folder(root) = &written {
                    let tree = S::folder_tree_in(transaction, project).await?;
                    let inside = folders_inside(&tree, root.id);
                    S::trash_with_folder(transaction, root.id, inside, now).await?;
                }
                Ok(())
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::VersionChanged).about(
                &record,
                place,
                actor.person.id,
            )
        })?;
    let view = ctx.document_view(&actor, &held, &project, &after).await?;
    Ok(held.authorize(view))
}

/// Takes a folder or a document that was deleted on its own out of the trash (*Undo*): a folder
/// comes back with what was deleted with it, not with what was deleted before it (ADR-0051,
/// decision 11).
///
/// # Errors
/// `resource.not-found` for a project the person does not see or an address that names nothing
/// that was deleted on its own, `access.forbidden` without *See documents* and *Delete documents*,
/// `document.folder-in-trash` while the folder it sits in is in the trash, `document.name-taken`
/// when another took its name meanwhile, `document.folder-full`, `document.too-many`.
pub async fn restore_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DeleteDocument,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (project, held) = ctx
        .documents_of(&actor, &input.project, Some(Permission::DeleteDocuments))
        .await?;
    let current = ctx.entry_at(project.id, &input.entry).await?;
    if !current.deleted_on_its_own() {
        return Err(not_found());
    }
    let after = changed_entry(
        &current,
        current.name().to_owned(),
        current.parent(),
        None,
        &actor,
        ctx.now(),
    );
    let record = current.record();
    let place = Place::Project(project.id);
    let deleted_at = match &current {
        Entry::Folder(folder) => folder.deleted_at,
        Entry::Document(document) => document.deleted_at,
    };
    let event = ctx.event(
        by(actor.person.id),
        record.clone(),
        vec![
            FieldChange {
                field: member::DELETED_AT.to_owned(),
                before: deleted_at.map(|at| json!(at.to_string())),
                after: None,
            },
            counted_up(current.version()),
        ],
    )?;
    let spot = Spot {
        project: project.id,
        folder: current.parent(),
        name: current.name().to_owned(),
        own: Some(Own::of(&current)),
        joins: true,
    };
    let (why, written, version) = (Why::default(), after.clone(), current.version());
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_documents(transaction, spot.project).await?;
                spot.parent_not_in_trash::<S>(transaction, &stopped).await?;
                spot.judge::<S>(transaction, &stopped).await?;
                if !update_entry::<S>(transaction, &written, version).await? {
                    return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                }
                if let Entry::Folder(root) = &written {
                    S::restore_with_folder(transaction, root.id).await?;
                }
                // Counted after what came back is written: the change goes back when it is more.
                if S::documents_outside_trash(transaction, spot.project).await?
                    > bb_core::document::DOCUMENTS_PER_PROJECT_MAX as u64
                {
                    return Err(stopped.stop::<S>(ErrorCode::DocumentsTooMany));
                }
                Ok(())
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::VersionChanged).about(
                &record,
                place,
                actor.person.id,
            )
        })?;
    let view = ctx.document_view(&actor, &held, &project, &after).await?;
    Ok(held.authorize(view))
}
