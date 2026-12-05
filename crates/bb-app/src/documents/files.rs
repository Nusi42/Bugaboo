//! Files of the documents are files of `bb-files` (DOC-01, ADR-0032, amendment 2026-12-04): the one
//! upload in parts with its limits and type check, the one signed download that judges the
//! document again on every use, the previews in the child process and the clean-up. A new file and
//! a new version of a file are each an upload that ends in a version with its author, time and
//! change note (DOC-02).

use std::sync::Arc;

use bb_core::ErrorCode;
use bb_core::document::{Document, DocumentVersion, EntryKind, clean_document_name};
use bb_core::event::RecordKind;
use bb_core::files::UploadTarget;
use bb_core::id::{DocumentId, DocumentVersionId, JobId, ProjectId};
use bb_core::version::{FIRST_VERSION, Version, counted_up, next};
use bb_policy::{Authorized, Evaluation, Permission};
use serde_json::json;

use super::place::{Entry, not_found};
use super::spot::{Spot, room_for_a_document};
use super::types::{DocumentView, FinishDocumentUpload, StartDocumentUploadQuery};
use super::write::{member, note_of, version_changes};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, by, entity, internal, set_to};
use crate::files::UploadView;
use crate::files::{FileOf, first_preview_status, preview_payload, stored_file_of};
use crate::jobs::JobKind;
use crate::projects::Why;

impl<S: AuthStore> Ctx<'_, S> {
    /// The project of an upload of the documents and what the actor holds there, when they may
    /// still add it: *See documents* and *Change documents*, and the folder or the file it is for
    /// is still there outside the trash.
    pub(crate) async fn document_upload_place(
        &self,
        actor: &Actor,
        target: UploadTarget,
    ) -> Result<(ProjectId, Arc<Evaluation>), AppError> {
        let failed = |error| internal::<S>(&error);
        let project = match target {
            UploadTarget::Issue { .. } => return Err(not_found()),
            UploadTarget::NewDocument { project, folder } => {
                if let Some(folder) = folder {
                    self.store()
                        .folder_by_id(folder)
                        .await
                        .map_err(failed)?
                        .filter(|found| found.project == project && found.deleted_at.is_none())
                        .ok_or_else(not_found)?;
                }
                project
            }
            UploadTarget::NewVersion { project, document } => {
                self.store()
                    .document_by_id(document)
                    .await
                    .map_err(failed)?
                    .filter(|found| {
                        found.project == project
                            && found.kind == EntryKind::File
                            && found.deleted_at.is_none()
                    })
                    .ok_or_else(not_found)?;
                project
            }
        };
        let held = self
            .documents_at(actor, project, Some(Permission::ChangeDocuments))
            .await?;
        Ok((project, held))
    }

    /// The version of a file and its document, when the person still sees the documents of its
    /// project and the document is not in the trash: what a signed link opens (ADR-0051, decision
    /// 3). Anything else answers `resource.not-found`, like a version that is not there.
    pub(crate) async fn visible_version(
        &self,
        actor: &Actor,
        id: DocumentVersionId,
    ) -> Result<DocumentVersion, AppError> {
        let failed = |error| internal::<S>(&error);
        let version = self
            .store()
            .document_version(id)
            .await
            .map_err(failed)?
            .ok_or_else(not_found)?;
        let document = self
            .store()
            .document_by_id(version.document)
            .await
            .map_err(failed)?
            .filter(|document| document.deleted_at.is_none())
            .ok_or_else(not_found)?;
        self.documents_at(actor, document.project, None)
            .await
            .map_err(|_| not_found())?;
        Ok(version)
    }
}

/// Starts an upload of a new file into a folder of a project (or its top), or of a new version of
/// a file. The parts, the state and the cancel of an upload are the routes every upload uses.
///
/// # Errors
/// `resource.not-found` for a project the person does not see, a folder or file that is not there
/// outside the trash; `access.forbidden` without *See documents* and *Change documents`;
/// `request.invalid` for a folder and a file at once, a page, a name that is no file name or a file
/// without bytes; `file.too-big`, `file.type-blocked` and `limit.reached` as for every upload.
pub async fn start_document_upload<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: StartDocumentUploadQuery,
) -> Result<Authorized<UploadView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (project, held) = ctx
        .documents_of(&actor, &input.project, Some(Permission::ChangeDocuments))
        .await?;
    let target = match (&input.document, &input.folder) {
        (Some(_), Some(_)) => return Err(ErrorCode::InvalidRequest.into()),
        (Some(document), None) => {
            let document = ctx.document_named(project.id, document).await?;
            if document.kind != EntryKind::File {
                return Err(ErrorCode::InvalidRequest.into());
            }
            UploadTarget::NewVersion {
                project: project.id,
                document: document.id,
            }
        }
        (None, folder) => UploadTarget::NewDocument {
            project: project.id,
            folder: ctx
                .folder_named(project.id, folder.as_deref())
                .await?
                .map(|found| found.id),
        },
    };
    let view = ctx
        .open_upload(
            &actor,
            target,
            project.id,
            &input.name,
            input.size,
            || async { Ok(()) },
        )
        .await?;
    Ok(held.authorize(view))
}

/// What the finish of an upload of the documents writes: a new file, or a new version of one.
#[derive(Clone)]
enum Finished {
    /// A new document with its first version.
    New(Document),
    /// A new version of this file, made on the version it had when the upload was finished.
    Version(DocumentId, i64),
}

/// Finishes an upload of the documents: the whole file is read once and judged, and it becomes a
/// new file in its folder or a new version of its file, with the change note. A file stored already
/// is not stored again.
///
/// # Errors
/// As for the finish of every upload (`file.incomplete`, `file.too-big`, `file.type-blocked`), and
/// `resource.not-found` for an upload that is not the person's or not of the documents, or whose
/// folder or file went; `request.invalid` for a note that cannot be one; `document.name-taken`,
/// `document.folder-full` and `document.too-many` for a new file.
pub async fn finish_document_upload<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FinishDocumentUpload,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let upload = ctx.own_upload(&actor, input.upload).await?;
    let target = upload
        .target()
        .filter(|target| !matches!(target, UploadTarget::Issue { .. }))
        .ok_or_else(not_found)?;
    let note = note_of(input.note.as_deref())?;
    let (project_id, held) = ctx.upload_place_or_end(&actor, &upload).await?;
    let project = ctx
        .store()
        .project(project_id)
        .await
        .map_err(|error| internal::<S>(&error))?
        .ok_or_else(not_found)?;
    let inspected = ctx.inspect_to_finish(&upload, project_id).await?;
    // The file is held from the moment its bytes are put into the store until its version is there,
    // so the daily clean-up cannot take the bytes of a file that nothing points to yet.
    let _hold = ctx.files().hold(inspected.hash).await;
    ctx.files()
        .keep_upload(upload.id, inspected.hash)
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?;
    // While the virus check is on the file waits for it, with its preview; content that was held
    // back is held back at once (ADR-0052, decision 2).
    let check = ctx.check_of_new(inspected.hash).await?;
    let held_back = check.held_back().cloned();
    let now = ctx.now();
    let finished = match target {
        UploadTarget::NewVersion { document, .. } => {
            let current = ctx
                .store()
                .document_by_id(document)
                .await
                .map_err(|error| internal::<S>(&error))?
                .ok_or_else(not_found)?;
            Finished::Version(document, current.version)
        }
        UploadTarget::NewDocument { project, folder } => {
            let address = ctx.free_address(project).await?;
            Finished::New(Document {
                id: DocumentId::generate(&mut ctx.ids())
                    .map_err(|error| AppError::Internal(error.to_string()))?,
                address,
                project,
                folder,
                kind: EntryKind::File,
                name: clean_document_name(&upload.name).ok_or(ErrorCode::InvalidRequest)?,
                made_by: actor.person.id,
                made_at: now,
                changed_by: actor.person.id,
                changed_at: now,
                deleted_at: None,
                deleted_with: None,
                version: FIRST_VERSION,
            })
        }
        UploadTarget::Issue { .. } => return Err(not_found()),
    };
    let document_id = match &finished {
        Finished::New(document) => document.id,
        Finished::Version(document, _) => *document,
    };
    let mut ids = ctx.ids();
    let id_failed = |error: bb_core::id::IdError| AppError::Internal(error.to_string());
    let (version_id, job) = (
        DocumentVersionId::generate(&mut ids).map_err(id_failed)?,
        JobId::generate(&mut ids).map_err(id_failed)?,
    );
    drop(ids);
    let version = DocumentVersion {
        id: version_id,
        document: document_id,
        record_version: FIRST_VERSION,
        author: actor.person.id,
        saved_at: now,
        note,
        text: None,
        file: Some(inspected.hash),
        file_name: Some(upload.name.clone()),
        preview: check.preview_of(
            ctx.preview_allowed(
                actor.person.id,
                first_preview_status(&inspected.sniffed.media_type),
                now,
            )
            .await?,
        ),
    };
    let file = stored_file_of(inspected, now);
    let mut changes = match &finished {
        Finished::New(document) => vec![
            set_to(member::PROJECT, json!(project_id.to_string())),
            set_to(member::ADDRESS, json!(document.address.to_string())),
            set_to(member::KIND, json!(EntryKind::File.code())),
            set_to(member::NAME, json!(document.name)),
            set_to(
                member::FOLDER,
                json!(document.folder.map(|folder| folder.to_string())),
            ),
        ],
        Finished::Version(..) => Vec::new(),
    };
    changes.extend(version_changes(&version, None));
    if let Finished::Version(_, base) = &finished {
        changes.push(counted_up(*base));
    }
    let mut events = vec![ctx.event(
        by(actor.person.id),
        entity(RecordKind::Document, document_id),
        changes,
    )?];
    if let Some(known) = &held_back {
        events.push(ctx.held_back_event(FileOf::Version(&version), known)?);
    }
    let (queue, payload) = (JobKind::PreviewFile.name()?, preview_payload(version.id));
    let (why, upload_id) = (Why::default(), upload.id);
    let stopped = why.clone();
    let (stored_file, stored_version, writing) = (file.clone(), version.clone(), finished.clone());
    let person = actor.person.id;
    let written = ctx
        .store()
        .record_changes(&events, move |transaction| {
            Box::pin(async move {
                if !S::delete_upload(transaction, upload_id).await? {
                    return Err(stopped.stop::<S>(ErrorCode::NotFound));
                }
                S::lock_documents(transaction, project_id).await?;
                let document = match writing {
                    Finished::New(document) => {
                        Spot {
                            project: project_id,
                            folder: document.folder,
                            name: document.name.clone(),
                            own: None,
                            joins: true,
                        }
                        .judge::<S>(transaction, &stopped)
                        .await?;
                        room_for_a_document::<S>(transaction, project_id, &stopped).await?;
                        S::insert_stored_file(transaction, &stored_file).await?;
                        S::insert_document(transaction, &document).await?;
                        document
                    }
                    Finished::Version(id, base) => {
                        let Some(stored) = S::document_by_id_in(transaction, id)
                            .await?
                            .filter(|found| found.deleted_at.is_none())
                        else {
                            return Err(stopped.stop::<S>(ErrorCode::NotFound));
                        };
                        let after = Document {
                            changed_by: person,
                            changed_at: now,
                            version: next(stored.version),
                            ..stored
                        };
                        if !S::update_document(transaction, &after, Version::new(base)).await? {
                            return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                        }
                        S::insert_stored_file(transaction, &stored_file).await?;
                        after
                    }
                };
                check.start::<S>(transaction, now).await?;
                let stored_version = DocumentVersion {
                    record_version: document.version,
                    ..stored_version
                };
                S::insert_document_version(transaction, &stored_version).await?;
                // Every version of a file has a job of its own, also one of a file that is stored
                // already, so the answer is the same for a new file and for one that exists.
                if check.previews_now(stored_version.preview) {
                    S::enqueue_job(transaction, job, &queue, &payload, now, now).await?;
                }
                Ok(document)
            })
        })
        .await
        .map_err(|error| why.said_or_failed::<S>(&error));
    let document = match written {
        Ok(document) => document,
        Err(error) => {
            // A place, a name or the room was taken while this upload was finished: the upload
            // ends, and the bytes of its file go too when nothing else points to them.
            if matches!(error, AppError::Refused(_)) {
                ctx.end_refused_finish(&upload, file.hash).await;
            }
            return Err(error);
        }
    };
    if held_back.is_some() {
        ctx.after_held_back(FileOf::Version(&version)).await?;
    }
    let view = ctx
        .document_view(&actor, &held, &project, &Entry::Document(document))
        .await?;
    Ok(held.authorize(view))
}
