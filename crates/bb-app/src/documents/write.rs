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
    clean_document_name, is_inside,
};
use bb_core::event::{EntityKind, FieldChange, RecordKind};

use bb_core::id::{FolderId, ProjectId};
use bb_core::sign_in::SecurityAction;
use bb_core::version::{Version, counted_up, next};
use bb_policy::{Authorized, Permission, Place, move_lifts_a_restriction};
use jiff::Timestamp;
use serde_json::json;

use super::file_lock::{no_others_locks_below, no_others_locks_in};
use super::place::{Entry, Reached, Seen, not_found};
use super::spot::{Own, Spot};
use super::types::{ChangeDocument, DeleteDocument, DocumentView};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, by, internal, set_to};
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
    pub(crate) const TEXT: &str = bb_core::document::version_members::TEXT;
    /// The *Change note* of a new version.
    pub(crate) const NOTE: &str = bb_core::document::version_members::NOTE;
    /// The stored file of a new version of a file, by its hash.
    pub(crate) const FILE: &str = bb_core::document::version_members::FILE;
    /// The name a new version of a file was uploaded with.
    pub(crate) const FILE_NAME: &str = bb_core::document::version_members::FILE_NAME;
    /// The groups a folder or a document is restricted to, by their IDs.
    pub(crate) const RESTRICTED_TO: &str = "restricted-to";
    /// Whether a restricted folder is also kept from AI.
    pub(crate) const KEPT_FROM_AI: &str = "kept-from-ai";
    /// The ready-made page a new page was copied from: its mentions are the ready-made page's,
    /// and tell nobody when the page is made.
    pub(crate) const READY_MADE: &str = "ready-made";
    /// What happened to a document, in a notification about it (`DocumentNews`).
    pub(crate) const NEWS: &str = "document-news";
    /// The holder of the lock for editing of a file: set when it is taken, cleared when it ends.
    pub(crate) const FILE_LOCK: &str = bb_core::whose::members::FILE_LOCK;
    /// What the holder of a file lock is told (`FileLockNote`).
    pub(crate) const FILE_LOCK_NOTE: &str = "file-lock-note";
    /// The person an event tells.
    pub(crate) const TOLD: &str = bb_core::whose::members::TOLD;
    /// The number of a version deleted for good (*Delete this version*): never what it held.
    pub(crate) const VERSION_DELETED: &str = "version-deleted";
    /// The number of the version a new version was restored from (*Restore*).
    pub(crate) const RESTORED_FROM: &str = "restored-from";
}

/// How often a new address is drawn when the one drawn is taken in the project.
const ADDRESS_TRIES: usize = 8;

/// The value of a folder in an event: its ID, or nothing for the top.
pub(super) fn folder_value(folder: Option<FolderId>) -> serde_json::Value {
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
        project: ProjectId,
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

/// What an entry is.
pub(crate) const fn kind_of(entry: &Entry) -> EntryKind {
    match entry {
        Entry::Folder(_) => EntryKind::Folder,
        Entry::Document(document) => document.kind,
    }
}

/// The entry as a change leaves it: its name, its folder, whether and when it is in the trash, who
/// changed it, and its next version.
pub(super) fn changed_entry(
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
pub(super) async fn update_entry<S: AuthStore>(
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
/// documents* and *Change documents*; `document.restriction-would-lift` for a move out of a
/// restricted folder without *Decide who has which role*; `request.invalid` when nothing is asked or for a name that
/// cannot be one; `document.name-taken`, `document.folder-full`, `document.into-itself`, and
/// `edit.version-changed` when somebody changed it since it was looked at.
pub async fn change_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ChangeDocument,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (Reached { project, seen }, current) = ctx
        .entry_reached(
            &actor,
            (&input.project, &input.entry),
            Permission::ChangeDocuments,
        )
        .await?;
    let Seen {
        held,
        sight,
        restrictions,
    } = seen;
    if current.in_trash() {
        return Err(not_found());
    }
    // Only the holder of a file's lock renames or moves it (ADR-0051, decision 10).
    if input.name.is_some() || input.folder.is_some() {
        ctx.refuse_others_lock(&current, actor.person.id).await?;
    }
    if input.name.is_none() && input.folder.is_none() && input.fields.is_empty() {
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
    let folder = ctx
        .folder_after(&sight, input.folder.as_ref(), current.parent())
        .await?;
    let (own, changes) = ctx
        .planned_change(&actor, &held, (&current, &input), (&name, folder))
        .await?;
    if changes.len() == 1 {
        let view = ctx
            .document_view(&actor, &held, &project, &restrictions, &current)
            .await?;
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
    let (own_writes, item) = (own.writes(), written.record().id);
    let kind = EntityKind::from(RecordKind::Document);
    let (stopped, person) = (why.clone(), actor.person.id);
    let (from, may_lift) = (current.parent(), held.allows(Permission::DecideRoles));
    let lifted = ctx
        .store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_documents(transaction, spot.project).await?;
                for (field, cells) in &own_writes {
                    S::put_field_value(transaction, kind.clone(), item, *field, cells).await?;
                }
                let lifted =
                    judge_move::<S>(transaction, (&spot, &written), (from, may_lift), &stopped)
                        .await?;
                no_others_locks_below::<S>(transaction, (spot.project, &written), person, &stopped)
                    .await?;
                spot.judge::<S>(transaction, &stopped).await?;
                if update_entry::<S>(transaction, &written, version).await? {
                    Ok(lifted)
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
    if lifted {
        ctx.note(
            SecurityAction::DocumentRestrictionLifted,
            Some(actor.person.id),
            Some(record),
        )
        .await;
    }
    let view = ctx
        .document_view(&actor, &held, &project, &restrictions, &after)
        .await?;
    Ok(held.authorize(view))
}

/// Judges, inside the change after the lock of the project's documents, a move of `moved` from
/// `from` to the place of `spot`: a folder never goes into itself (ADR-0051, decision 1), and a move
/// out of a restricted folder, which shows it to more people, is refused unless the person may
/// decide who has which role (`may_lift`, decision 6). Says whether the move takes it out of a
/// restricted folder, for the security log.
///
/// # Errors
/// The store's "aborted" error with `document.into-itself` or `document.restriction-would-lift`
/// said in `stopped`; the error of the store.
async fn judge_move<S: AuthStore>(
    transaction: &mut S::Transaction,
    (spot, moved): (&Spot, &Entry),
    (from, may_lift): (Option<FolderId>, bool),
    stopped: &Why,
) -> Result<bool, S::Error> {
    if !spot.joins {
        return Ok(false);
    }
    if let Entry::Folder(folder) = moved {
        let tree = S::folder_tree_in(transaction, spot.project).await?;
        if is_inside(&tree, folder.id, spot.folder) {
            return Err(stopped.stop::<S>(ErrorCode::DocumentIntoItself));
        }
    }
    let restrictions = S::restrictions_of_in(transaction, vec![spot.project]).await?;
    if restrictions.is_empty() {
        return Ok(false);
    }
    let tree = S::folder_places_in(transaction, vec![spot.project]).await?;
    let lifts = move_lifts_a_restriction(&tree, &restrictions, from, spot.folder);
    if lifts && !may_lift {
        return Err(stopped.stop::<S>(ErrorCode::DocumentRestrictionWouldLift));
    }
    Ok(lifts)
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The actor, the documents of the project they reach with *Delete documents*, and the folder
    /// or document `input` names that they see: what a delete and a restore start from.
    async fn entry_to_delete(
        &self,
        input: &DeleteDocument,
    ) -> Result<(Actor, Reached, Entry), AppError> {
        let actor = self.actor(&input.session_token).await?;
        let (reached, entry) = self
            .entry_reached(
                &actor,
                (&input.project, &input.entry),
                Permission::DeleteDocuments,
            )
            .await?;
        Ok((actor, reached, entry))
    }

    /// What a delete of `input` starts from, judged as [`delete_document`] judges it before it
    /// writes: the folder or document is outside the trash and nobody else holds a lock on it.
    async fn deletable(&self, input: &DeleteDocument) -> Result<(Actor, Reached, Entry), AppError> {
        let (actor, reached, current) = self.entry_to_delete(input).await?;
        if current.in_trash() {
            return Err(not_found());
        }
        self.refuse_others_lock(&current, actor.person.id).await?;
        Ok((actor, reached, current))
    }

    /// Whether [`delete_document`] would put what `input` names into the trash now, without
    /// writing anything: what the preview of *Undo my run* judges a page by (M10-F12).
    ///
    /// # Errors
    /// As for [`delete_document`], besides a change made meanwhile.
    pub(crate) async fn preview_delete_document(
        &self,
        input: &DeleteDocument,
    ) -> Result<(), AppError> {
        self.deletable(input).await.map(drop)
    }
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
    let (actor, Reached { project, seen }, current) = ctx.deletable(&input).await?;
    let Seen {
        held, restrictions, ..
    } = seen;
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
    let (stopped, person) = (why.clone(), actor.person.id);
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                let project = written.project();
                S::lock_documents(transaction, project).await?;
                if !update_entry::<S>(transaction, &written, version).await? {
                    return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                }
                if let Entry::Folder(root) = &written {
                    let inside =
                        no_others_locks_in::<S>(transaction, (project, root.id), person, &stopped)
                            .await?;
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
    let view = ctx
        .document_view(&actor, &held, &project, &restrictions, &after)
        .await?;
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
    let (actor, Reached { project, seen }, current) = ctx.entry_to_delete(&input).await?;
    let Seen {
        held, restrictions, ..
    } = seen;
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
    let deleted_at = current.deleted_at();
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
    let view = ctx
        .document_view(&actor, &held, &project, &restrictions, &after)
        .await?;
    Ok(held.authorize(view))
}
