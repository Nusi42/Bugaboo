//! Files of the documents are files of `bb-files` (DOC-01, ADR-0032, amendment 2026-12-04): the one
//! upload in parts with its limits and type check, the one signed download that judges the
//! document again on every use, the previews in the child process and the clean-up. A new file and
//! a new version of a file are each an upload that ends in a version with its author, time and
//! change note (DOC-02).

use bb_core::ErrorCode;
use bb_core::document::{Document, DocumentVersion, EntryKind, clean_document_name};
use bb_core::event::{FieldChange, RecordKind};
use bb_core::files::{StoredFile, Upload, UploadTarget};
use bb_core::id::{DocumentId, DocumentVersionId, JobId, ProjectId, UserId};
use bb_core::security_log::Digest;
use bb_core::version::{FIRST_VERSION, Version, counted_up, next};
use bb_policy::{Authorized, Permission};
use jiff::Timestamp;
use serde_json::json;

use super::file_lock::lock_end_change;
use super::place::{Entry, Reached, Seen, not_found};
use super::spot::{Spot, room_for_a_document};
use super::text::QueuedJob;
use super::types::{DocumentView, FinishDocumentUpload, StartDocumentUploadQuery};
use super::write::{member, note_of, version_changes};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, by, entity, internal, set_to};
use crate::files::UploadView;
use crate::files::{CheckOfNew, FileOf, first_preview_status, preview_payload, stored_file_of};
use crate::jobs::JobKind;
use crate::projects::Why;

impl<S: AuthStore> Ctx<'_, S> {
    /// The documents of the project of an upload as the actor reaches them, when they may still
    /// add it: *See documents* and *Change documents*, and the folder or the file it is for is
    /// still there outside the trash, and they see it.
    pub(crate) async fn document_upload_place(
        &self,
        actor: &Actor,
        target: UploadTarget,
    ) -> Result<Reached, AppError> {
        let failed = |error| internal::<S>(&error);
        let (project, entry) = match target {
            UploadTarget::Issue { .. } => return Err(not_found()),
            UploadTarget::NewDocument { project, folder } => {
                let entry = match folder {
                    Some(folder) => Some(Entry::Folder(
                        self.store()
                            .folder_by_id(folder)
                            .await
                            .map_err(failed)?
                            .filter(|found| found.project == project && found.deleted_at.is_none())
                            .ok_or_else(not_found)?,
                    )),
                    None => None,
                };
                (project, entry)
            }
            UploadTarget::NewVersion { project, document } => {
                let document = self
                    .store()
                    .document_by_id(document)
                    .await
                    .map_err(failed)?
                    .filter(|found| {
                        found.project == project
                            && found.kind == EntryKind::File
                            && found.deleted_at.is_none()
                    })
                    .ok_or_else(not_found)?;
                (project, Some(Entry::Document(document)))
            }
        };
        let seen = self
            .documents_at(actor, project, Some(Permission::ChangeDocuments))
            .await?;
        if entry.is_some_and(|entry| !entry.seen_in(&seen.sight)) {
            return Err(not_found());
        }
        let project = self
            .store()
            .project(project)
            .await
            .map_err(failed)?
            .ok_or_else(not_found)?;
        Ok(Reached { project, seen })
    }

    /// Where the actor's own upload of the documents goes, and the documents of its project as
    /// [`Self::document_upload_place`] reaches them; a refusal ends the upload. An upload of an
    /// issue is none of the documents.
    async fn document_upload_reached(
        &self,
        actor: &Actor,
        upload: &Upload,
    ) -> Result<(UploadTarget, Reached), AppError> {
        let target = upload
            .target()
            .filter(|target| !matches!(target, UploadTarget::Issue { .. }))
            .ok_or_else(not_found)?;
        let found = self.document_upload_place(actor, target).await;
        Ok((target, self.ended_if_refused(upload, found).await?))
    }

    /// The version of a file and its document, when the person still sees the document and it is
    /// not in the trash: what a signed link opens (ADR-0051, decision 3). Anything else answers
    /// `resource.not-found`, like a version that is not there.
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
        let seen = self
            .documents_at(actor, document.project, None)
            .await
            .map_err(|_| not_found())?;
        if !seen.sight.sees_document(&document) {
            return Err(not_found());
        }
        Ok(version)
    }
}

/// Starts an upload of a new file into a folder of a project (or its top), or of a new version of
/// a file. The parts, the state and the cancel of an upload are the routes every upload uses.
///
/// # Errors
/// `resource.not-found` for a project the person does not see, a folder or file that is not there
/// outside the trash; `access.forbidden` without *See documents* and *Change documents*;
/// `request.invalid` for a folder and a file at once, a page, a name that is no file name or a file
/// without bytes; `file.too-big`, `file.type-blocked` and `limit.reached` as for every upload.
pub async fn start_document_upload<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: StartDocumentUploadQuery,
) -> Result<Authorized<UploadView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let Reached { project, seen } = ctx
        .documents_of(&actor, &input.project, Some(Permission::ChangeDocuments))
        .await?;
    let Seen { held, sight, .. } = seen;
    let target = match (&input.document, &input.folder) {
        (Some(_), Some(_)) => return Err(ErrorCode::InvalidRequest.into()),
        (Some(document), None) => {
            let document = ctx.document_named(&sight, document).await?;
            if document.kind != EntryKind::File {
                return Err(ErrorCode::InvalidRequest.into());
            }
            // Only the holder of a lock uploads a new version (ADR-0051, decision 10).
            ctx.lock_of_holder(&document, actor.person.id).await?;
            UploadTarget::NewVersion {
                project: project.id,
                document: document.id,
            }
        }
        (None, folder) => UploadTarget::NewDocument {
            project: project.id,
            folder: ctx
                .folder_named(&sight, folder.as_deref())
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
    /// A new version of this file, made on the version it had when the upload was finished; it
    /// ends the lock of its holder unless *Keep it locked* (`ends_lock`).
    Version {
        document: DocumentId,
        base: i64,
        ends_lock: bool,
    },
}

impl Finished {
    /// The document it is about.
    const fn document(&self) -> DocumentId {
        match self {
            Self::New(document) => document.id,
            Self::Version { document, .. } => *document,
        }
    }

    /// The document the finish writes, inside its change after the lock of the project's
    /// documents: a new file judged at its place, or the file counted up on the version it had when
    /// the upload was finished. The stored file goes in either way.
    async fn write<S: AuthStore>(
        self,
        transaction: &mut S::Transaction,
        (project, person, now): (ProjectId, UserId, Timestamp),
        file: &StoredFile,
        stopped: &Why,
    ) -> Result<Document, S::Error> {
        match self {
            Self::New(document) => {
                Spot {
                    project,
                    folder: document.folder,
                    name: document.name.clone(),
                    own: None,
                    joins: true,
                }
                .judge::<S>(transaction, stopped)
                .await?;
                room_for_a_document::<S>(transaction, project, stopped).await?;
                S::insert_stored_file(transaction, file).await?;
                S::insert_document(transaction, &document).await?;
                Ok(document)
            }
            Self::Version {
                document: id,
                base,
                ends_lock,
            } => {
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
                S::insert_stored_file(transaction, file).await?;
                if ends_lock {
                    S::delete_file_lock(transaction, id).await?;
                }
                Ok(after)
            }
        }
    }
}

/// The members of the event of a finished upload: what a new file is, then the version, the end of
/// the lock of its author, and the version counted up for a new version of a file.
fn finish_changes(
    project: ProjectId,
    finished: &Finished,
    version: &DocumentVersion,
) -> Vec<FieldChange> {
    let mut changes = match finished {
        Finished::New(document) => vec![
            set_to(member::PROJECT, json!(project.to_string())),
            set_to(member::ADDRESS, json!(document.address.to_string())),
            set_to(member::KIND, json!(EntryKind::File.code())),
            set_to(member::NAME, json!(document.name)),
            set_to(
                member::FOLDER,
                json!(document.folder.map(|folder| folder.to_string())),
            ),
        ],
        Finished::Version { .. } => Vec::new(),
    };
    changes.extend(version_changes(version, None));
    if let Finished::Version {
        base, ends_lock, ..
    } = finished
    {
        changes.extend(ends_lock.then(|| lock_end_change(version.author)));
        changes.push(counted_up(*base));
    }
    changes
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The jobs of a new version of a file: its preview and the reading of its text for search,
    /// each once the file may be given; while it waits, the check queues them.
    fn jobs_of_version(
        &self,
        check: &CheckOfNew,
        version: &DocumentVersion,
        preview_job: JobId,
        file: &StoredFile,
    ) -> Result<Vec<QueuedJob>, AppError> {
        let mut jobs = Vec::new();
        if check.previews_now(version.preview) {
            jobs.push((
                preview_job,
                JobKind::PreviewFile.name()?,
                preview_payload(version.id),
            ));
        }
        jobs.extend(self.text_job_for(check.state().is_given(), file)?);
        Ok(jobs)
    }

    /// The IDs of a new version and of the job of its preview.
    fn version_and_job(&self) -> Result<(DocumentVersionId, JobId), AppError> {
        let mut ids = self.ids();
        let failed = |error: bb_core::id::IdError| AppError::Internal(error.to_string());
        Ok((
            DocumentVersionId::generate(&mut ids).map_err(failed)?,
            JobId::generate(&mut ids).map_err(failed)?,
        ))
    }

    /// What follows the change of a finish: when it was refused (a place, a name or the room was
    /// taken meanwhile) the upload ends, and the bytes of its file go too when nothing else points
    /// to them; when the content was held back, what a held-back file asks for is done.
    async fn after_finish(
        &self,
        written: Result<Document, AppError>,
        (upload, hash): (&Upload, Digest),
        held_back: bool,
        version: &DocumentVersion,
    ) -> Result<Document, AppError> {
        let document = match written {
            Ok(document) => document,
            Err(error) => {
                if matches!(error, AppError::Refused(_)) {
                    self.end_refused_finish(upload, hash).await;
                }
                return Err(error);
            }
        };
        if held_back {
            self.after_held_back(FileOf::Version(version)).await?;
        }
        Ok(document)
    }

    /// What the finish of `upload` for `target` writes: a new file of its name in its folder, with
    /// a free address, or a new version of the file on the version it has now, which ends the
    /// lock of its holder unless `input` keeps it.
    async fn finished_of(
        &self,
        actor: &Actor,
        (target, upload): (UploadTarget, &Upload),
        input: &FinishDocumentUpload,
        now: Timestamp,
    ) -> Result<Finished, AppError> {
        let name = &upload.name;
        Ok(match target {
            UploadTarget::NewVersion { document, .. } => {
                let current = self
                    .store()
                    .document_by_id(document)
                    .await
                    .map_err(|error| internal::<S>(&error))?
                    .ok_or_else(not_found)?;
                // Nobody but the holder of a lock uploads a new version; a lock taken since counts
                // the file up, so the change is stale (ADR-0051, decision 10).
                let ends_lock = self
                    .lock_ends_by_new_version(&current, actor.person.id, input.keep_locked)
                    .await?;
                Finished::Version {
                    document,
                    base: current.version,
                    ends_lock,
                }
            }
            UploadTarget::NewDocument { project, folder } => {
                let address = self.free_address(project).await?;
                Finished::New(Document {
                    id: DocumentId::generate(&mut self.ids())
                        .map_err(|error| AppError::Internal(error.to_string()))?,
                    address,
                    project,
                    folder,
                    kind: EntryKind::File,
                    name: clean_document_name(name).ok_or(ErrorCode::InvalidRequest)?,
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
        })
    }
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
    let note = note_of(input.note.as_deref())?;
    let (target, Reached { project, seen }) = ctx.document_upload_reached(&actor, &upload).await?;
    let (held, project_id) = (&seen.held, project.id);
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
    let finished = ctx
        .finished_of(&actor, (target, &upload), &input, now)
        .await?;
    let (version_id, job) = ctx.version_and_job()?;
    let version = DocumentVersion {
        id: version_id,
        document: finished.document(),
        record_version: FIRST_VERSION,
        number: FIRST_VERSION,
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
    let jobs = ctx.jobs_of_version(&check, &version, job, &file)?;
    let mut events = vec![ctx.event(
        by(actor.person.id),
        entity(RecordKind::Document, finished.document()),
        finish_changes(project_id, &finished, &version),
    )?];
    if let Some(known) = &held_back {
        events.push(ctx.held_back_event(FileOf::Version(&version), known)?);
    }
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
                let document = writing
                    .write::<S>(
                        transaction,
                        (project_id, person, now),
                        &stored_file,
                        &stopped,
                    )
                    .await?;
                check.start::<S>(transaction, now).await?;
                let stored_version = DocumentVersion {
                    record_version: document.version,
                    ..stored_version
                };
                S::insert_document_version(transaction, &stored_version).await?;
                // Every version of a file has a job of its own, also one of a file that is stored
                // already, so the answer is the same for a new file and for one that exists.
                for (id, kind, payload) in &jobs {
                    S::enqueue_job(transaction, *id, kind, payload, now, now).await?;
                }
                Ok(document)
            })
        })
        .await
        .map_err(|error| why.said_or_failed::<S>(&error));
    let document = ctx
        .after_finish(written, (&upload, file.hash), held_back.is_some(), &version)
        .await?;
    let view = ctx
        .document_view(
            &actor,
            held,
            &project,
            &seen.restrictions,
            &Entry::Document(document),
        )
        .await?;
    Ok(held.authorize(view))
}
