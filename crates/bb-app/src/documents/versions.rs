//! The versions of a document compared, restored and deleted (DOC-02, ADR-0051, decision 4).
//!
//! *Compare* gives two versions side by side: the Markdown of each version of a page, whose words
//! the screen compares by the one comparison of *Show changes* (M3-F54), and each version of a file
//! with its preview, name, size, type, author and time. *Restore* makes a new version from an old
//! one with the change note *Restored from version 5*: a page through the one save of a page, under
//! its edit lock; a file as a new version that points to the same stored file. Nothing is lost.
//! *Delete this version* deletes one older version for good with *Manage versions*: never the
//! newest, never one inside the keep period of the project's documents; the copies of what it held
//! go out of the events in the same change, and the security log names who, which document and
//! which number, never the content.

use bb_core::ErrorCode;
use bb_core::document::{Document, DocumentVersion, EntryKind};
use bb_core::event::RecordKind;
use bb_core::id::DocumentVersionId;
use bb_core::message;
use bb_core::sign_in::SecurityAction;
use bb_core::version::{Version, counted_up, next};
use bb_policy::{Authorized, Evaluation, Permission, Place};
use serde_json::json;

use super::file_lock::lock_end_change;
use super::page::PageSave;
use super::place::{Entry, Reached, Seen, not_found};
use super::types::{
    CompareVersionsQuery, DeleteVersion, DocumentView, RestoreVersion, VersionComparison,
    VersionContent,
};
use super::write::{member, version_changes};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, by, entity, internal, set_to};
use crate::projects::Why;

impl<S: AuthStore> Ctx<'_, S> {
    /// The version of `document` with `number`.
    ///
    /// # Errors
    /// `resource.not-found` when the document has no version with that number.
    pub(super) async fn numbered(
        &self,
        document: &Document,
        number: i64,
    ) -> Result<DocumentVersion, AppError> {
        self.store()
            .version_numbered(document.id, number)
            .await
            .map_err(|error| internal::<S>(&error))?
            .ok_or_else(not_found)
    }

    /// One version as *Compare* shows it to `actor`.
    async fn version_content(
        &self,
        actor: &Actor,
        held: &Evaluation,
        version: &DocumentVersion,
    ) -> Result<VersionContent, AppError> {
        Ok(VersionContent {
            version: self.version_view(held, version).await?,
            text: version.text.clone(),
            file: self.file_view(actor, version).await?,
        })
    }

    /// The change note of a version restored from the version `number`, in the words of the
    /// catalog.
    fn restored_note(number: i64) -> String {
        message::documents_restored_from(number).render()
    }

    /// A new version of the file `document` that points to the stored file of `old`, on the version
    /// of the file the person looked at: *Restore* of a file.
    async fn restore_file(
        &self,
        actor: &Actor,
        document: &Document,
        old: &DocumentVersion,
        (version, keep_locked): (i64, bool),
    ) -> Result<Document, AppError> {
        let record = entity(RecordKind::Document, document.id);
        let place = Place::Project(document.project);
        if document.version != version {
            return Err(AppError::stale(record, place, actor.person.id));
        }
        // Like an upload: the holder's new version ends the lock unless *Keep it locked*.
        let ends_lock = self
            .lock_ends_by_new_version(document, actor.person.id, keep_locked)
            .await?;
        let now = self.now();
        let restored = DocumentVersion {
            id: DocumentVersionId::generate(&mut self.ids())
                .map_err(|error| AppError::Internal(error.to_string()))?,
            record_version: next(document.version),
            author: actor.person.id,
            saved_at: now,
            note: Some(Self::restored_note(old.number)),
            ..old.clone()
        };
        let mut changes = version_changes(&restored, None);
        changes.push(set_to(member::RESTORED_FROM, json!(old.number)));
        changes.extend(ends_lock.then(|| lock_end_change(actor.person.id)));
        changes.push(counted_up(version));
        let event = self.event(by(actor.person.id), record.clone(), changes)?;
        let after = Document {
            changed_by: actor.person.id,
            changed_at: now,
            ..document.clone()
        };
        let (why, written, from) = (Why::default(), after.clone(), old.id);
        let stopped = why.clone();
        // Held like an upload until the new version points to the stored file, so the daily
        // clean-up cannot take its bytes when the old version is deleted meanwhile.
        let _hold = match old.file {
            Some(hash) => Some(self.files().hold(hash).await),
            None => None,
        };
        self.store()
            .record_change(&event, move |transaction| {
                Box::pin(async move {
                    // The old version may have been deleted for good since it was read.
                    if S::document_version_in(transaction, from).await?.is_none() {
                        return Err(stopped.stop::<S>(ErrorCode::NotFound));
                    }
                    if !S::update_document(transaction, &written, Version::new(version)).await? {
                        return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                    }
                    if ends_lock {
                        S::delete_file_lock(transaction, written.id).await?;
                    }
                    S::insert_document_version(transaction, &restored).await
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
        Ok(Document {
            version: next(version),
            ..after
        })
    }
}

/// *Compare*: two versions of a document side by side, by their numbers: the Markdown of each
/// version of a page, the file of each version of a file. Also of a document in the trash.
///
/// # Errors
/// `resource.not-found` for a project the person does not see, an address that names no document,
/// or a number that names no version of it; `access.forbidden` without *See documents*.
pub async fn compare_versions<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: CompareVersionsQuery,
) -> Result<Authorized<VersionComparison>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let Reached { seen, .. } = ctx.documents_of(&actor, &input.project, None).await?;
    let Seen { held, sight, .. } = seen;
    let Entry::Document(document) = ctx.entry_at(&sight, &input.document).await? else {
        return Err(not_found());
    };
    let (from, to) = (
        ctx.numbered(&document, input.from).await?,
        ctx.numbered(&document, input.to).await?,
    );
    ctx.preload_people(&[from.author, to.author]).await?;
    let comparison = VersionComparison {
        from: ctx.version_content(&actor, &held, &from).await?,
        to: ctx.version_content(&actor, &held, &to).await?,
    };
    Ok(held.authorize(comparison))
}

/// *Restore*: a new version of a document made from an old one, with the change note *Restored
/// from version 5*, on the version of the document the person looked at. A page is saved under its
/// edit lock like every save; a file needs the person to hold its lock when somebody holds one.
///
/// # Errors
/// `resource.not-found` for a project the person does not see, an address that names no document
/// outside the trash, or a number that names no version of it; `access.forbidden` without *See
/// documents* and *Change documents*; for a page `edit.lock-lost`, `edit.taken-over` and
/// `edit.version-changed` as for every save, `request.invalid` without a lock token; for a file
/// `document.file-locked` and `edit.version-changed`.
pub async fn restore_version<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: RestoreVersion,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let Reached { project, seen } = ctx
        .documents_of(&actor, &input.project, Some(Permission::ChangeDocuments))
        .await?;
    let Seen {
        held,
        sight,
        restrictions,
    } = seen;
    let document = ctx.document_named(&sight, &input.document).await?;
    let old = ctx.numbered(&document, input.number).await?;
    let restored = match document.kind {
        EntryKind::Page => {
            let save = PageSave {
                text: old.text.clone().unwrap_or_default(),
                note: Some(Ctx::<S>::restored_note(old.number)),
                version: input.version,
                lock_token: input.lock_token.ok_or(ErrorCode::InvalidRequest)?,
                also: vec![set_to(member::RESTORED_FROM, json!(old.number))],
            };
            let (text_save, event, write) = ctx.page_save(&actor, &document, save).await?;
            ctx.save_text(
                actor.person.id,
                Place::Project(project.id),
                &text_save,
                &event,
                move |transaction| Box::pin(write.apply::<S>(transaction)),
            )
            .await?
        }
        EntryKind::File => {
            ctx.restore_file(&actor, &document, &old, (input.version, input.keep_locked))
                .await?
        }
        EntryKind::Folder => return Err(not_found()),
    };
    let view = ctx
        .document_view(
            &actor,
            &held,
            &project,
            &restrictions,
            &Entry::Document(restored),
        )
        .await?;
    Ok(held.authorize(view))
}

/// *Delete this version*: deletes one older version of a document for good, with *Manage
/// versions*, and the copies of what it held in the events about the document; the stored file of
/// a file goes too when nothing else points to it. The security log records who and which document,
/// and the event the number of the version, never what it held. A file that somebody else locked
/// keeps no older version from being deleted: the lock keeps the file itself, its new versions,
/// its name, its folder and its delete for its holder (ADR-0051, decision 10), and deleting an
/// older version changes none of those.
///
/// # Errors
/// `resource.not-found` for a project the person does not see, an address that names no document
/// outside the trash, or a number that names no version of it; `access.forbidden` without *See
/// documents* and *Manage versions*; `document.version-newest` for the newest version;
/// `document.version-kept` for a version inside the keep period of the project's documents.
pub async fn delete_version<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DeleteVersion,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let Reached { project, seen } = ctx
        .documents_of(&actor, &input.project, Some(Permission::ManageVersions))
        .await?;
    let Seen {
        held,
        sight,
        restrictions,
    } = seen;
    let document = ctx.document_named(&sight, &input.document).await?;
    let version = ctx.numbered(&document, input.number).await?;
    let failed = |error| internal::<S>(&error);
    let newest = ctx
        .store()
        .newest_version(document.id)
        .await
        .map_err(failed)?;
    if newest.is_none_or(|newest| newest.id == version.id) {
        return Err(ErrorCode::DocumentVersionNewest.into());
    }
    if let Some(cutoff) = ctx.document_keep_cutoff(project.id).await?
        && version.saved_at >= cutoff
    {
        return Err(ErrorCode::DocumentVersionKept.into());
    }
    let record = entity(RecordKind::Document, document.id);
    let event = ctx.event(
        by(actor.person.id),
        record.clone(),
        vec![set_to(member::VERSION_DELETED, json!(version.number))],
    )?;
    let (why, gone) = (Why::default(), version.clone());
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                if S::delete_document_version(transaction, &gone).await? {
                    Ok(())
                } else {
                    Err(stopped.stop::<S>(ErrorCode::NotFound))
                }
            })
        })
        .await
        .map_err(|error| why.said_or_failed::<S>(&error))?;
    ctx.note(
        SecurityAction::DocumentVersionDeleted,
        Some(actor.person.id),
        Some(record),
    )
    .await;
    if let Some(hash) = version.file {
        ctx.drop_file_if_unused(hash).await?;
    }
    let view = ctx
        .document_view(
            &actor,
            &held,
            &project,
            &restrictions,
            &Entry::Document(document),
        )
        .await?;
    Ok(held.authorize(view))
}
