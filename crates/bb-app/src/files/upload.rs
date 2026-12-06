//! Uploads in parts (ATT-01, ADR-0032 §2): start with the name and the size, send parts with their
//! offset, finish. An interrupted upload goes on from the last part the server has.
//!
//! The size is checked when the upload starts and the real type when the first part comes, so a
//! file that is too big or of a type the organization never accepts is refused before its parts
//! are stored; both are checked once more when the upload is finished, on the whole file.

use std::sync::Arc;

use bb_core::ErrorCode;
use bb_core::event::RecordKind;
use bb_core::files::{
    ATTACHMENTS_PER_ISSUE_MAX, Attachment, MediaType, OPEN_UPLOADS_BYTES_MAX, OPEN_UPLOADS_MAX,
    PART_BYTES, PREVIEW_WINDOW, PREVIEWS_PER_PERSON_MAX, PreviewKind, PreviewStatus, StoredFile,
    Upload, UploadTarget, clean_file_name,
};
use bb_core::id::{AttachmentId, CommentId, JobId, ProjectId, UploadId, UserId};
use bb_core::version::FIRST_VERSION;
use bb_policy::{Authorized, Evaluation};
use jiff::Timestamp;

use super::check::FileOf;
use super::file_store::{Inspected, PartError};
use super::rights::may_add;
use super::types::{
    AttachmentView, CancelUploadQuery, FinishUpload, SendPartQuery, StartUploadQuery,
    UploadStateQuery, UploadView,
};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, by, entity, internal};
use crate::jobs::JobKind;
use crate::projects::Why;

/// The bytes of a part, or a count, as the number the API says.
fn bytes_of(size: i64) -> u64 {
    u64::try_from(size).unwrap_or(0)
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The issue a file is for, when `actor` may add a file there now: whoever may change the
    /// issue adds files to it (a Guest only on the issues they reported), and the person who
    /// wrote a comment adds files to it while they may comment. An issue the actor may not see
    /// does not exist for them.
    pub(crate) async fn upload_target(
        &self,
        actor: &Actor,
        issue: &str,
        comment: Option<CommentId>,
    ) -> Result<(bb_core::issue::Issue, Arc<Evaluation>), AppError> {
        let (issue, held) = self.visible_issue(actor, issue).await?;
        match comment {
            Some(id) => {
                let (comment, _, _) = self.visible_comment(actor, id, false).await?;
                if comment.issue != issue.id {
                    return Err(self.not_found_like_a_hidden_issue(actor).await);
                }
                if !may_add(&held, &issue, Some(comment.author), actor.person.id) {
                    return Err(ErrorCode::Forbidden.into());
                }
            }
            None => {
                if !may_add(&held, &issue, None, actor.person.id) {
                    return Err(ErrorCode::Forbidden.into());
                }
            }
        }
        Ok((issue, held))
    }

    /// Refuses (`limit.reached`) when the issue holds as many files as it may, the ones in the
    /// trash included. Asked when an upload starts and again when it is finished.
    async fn room_for_one_more_file(&self, issue: bb_core::id::IssueId) -> Result<(), AppError> {
        let held = self
            .store()
            .attachment_count_of_issue(issue)
            .await
            .map_err(|error| internal::<S>(&error))?;
        if held >= ATTACHMENTS_PER_ISSUE_MAX as u64 {
            return Err(ErrorCode::LimitReached.into());
        }
        Ok(())
    }

    /// The project an upload goes to and what the actor holds there, when they may still add the
    /// file: for a file of an issue the issue's project, for a file of the documents the project of
    /// the documents (`documents::files`). A person who may not add it any more (their role was
    /// taken away, the issue or the folder went into the trash) ends the upload with the refusal:
    /// its bytes and its row are thrown away at once and not left for the daily clean-up.
    pub(crate) async fn upload_place_or_end(
        &self,
        actor: &Actor,
        upload: &Upload,
    ) -> Result<(ProjectId, Arc<Evaluation>), AppError> {
        let found = match upload.target() {
            Some(UploadTarget::Issue { issue, comment }) => self
                .upload_target(actor, &issue.to_string(), comment)
                .await
                .map(|(issue, held)| (issue.project, held)),
            Some(target) => self
                .document_upload_place(actor, target)
                .await
                .map(|reached| (reached.project.id, reached.seen.held)),
            None => Err(AppError::Internal(
                "an upload that names no target".to_owned(),
            )),
        };
        self.ended_if_refused(upload, found).await
    }

    /// `found`, after the upload ends when it is a refusal: its bytes and its row are thrown away at
    /// once and not left for the daily clean-up.
    pub(crate) async fn ended_if_refused<T>(
        &self,
        upload: &Upload,
        found: Result<T, AppError>,
    ) -> Result<T, AppError> {
        if matches!(found, Err(AppError::Refused(_))) {
            self.drop_upload(upload.id).await;
        }
        found
    }

    /// The issue and the rights of the actor for the finish of their own upload of a file of an
    /// issue; an upload of the documents is none here.
    async fn issue_upload_or_end(
        &self,
        actor: &Actor,
        upload: &Upload,
    ) -> Result<(bb_core::issue::Issue, Arc<Evaluation>), AppError> {
        let Some(UploadTarget::Issue { issue, comment }) = upload.target() else {
            return Err(self.not_found_like_a_hidden_issue(actor).await);
        };
        let found = self.upload_target(actor, &issue.to_string(), comment).await;
        if matches!(found, Err(AppError::Refused(_))) {
            self.drop_upload(upload.id).await;
        }
        found
    }

    /// Ends an upload whose finish was refused after its bytes were put into the store: the
    /// upload goes, and so do the bytes of its file when no file of that content is stored (the
    /// file is held by the caller, so nobody adds one meanwhile).
    pub(crate) async fn end_refused_finish(
        &self,
        upload: &Upload,
        hash: bb_core::security_log::Digest,
    ) {
        self.drop_upload(upload.id).await;
        let kept = self.store().stored_file(hash).await;
        if matches!(kept, Ok(None))
            && let Err(error) = self.files().delete(hash).await
        {
            tracing::warn!(cause = %error, "the bytes of a refused file could not be removed");
        }
    }

    /// The upload of the actor. Somebody else's upload does not exist for them.
    pub(crate) async fn own_upload(&self, actor: &Actor, id: UploadId) -> Result<Upload, AppError> {
        let found = self
            .store()
            .upload(id)
            .await
            .map_err(|error| internal::<S>(&error))?
            .filter(|upload| upload.person == actor.person.id);
        match found {
            Some(upload) => Ok(upload),
            None => Err(self.not_found_like_a_hidden_issue(actor).await),
        }
    }

    /// Throws an upload away: its bytes and its row. A failure is logged and not reported again:
    /// the daily clean-up finds what is left.
    pub(crate) async fn drop_upload(&self, id: UploadId) {
        if let Err(error) = self.files().discard_upload(id).await {
            tracing::warn!(cause = %error, "the bytes of an upload could not be removed");
        }
        if let Err(error) = self.store().delete_upload_row(id).await {
            tracing::warn!(cause = %S::describe(&error), "the row of an upload could not be removed");
        }
    }

    async fn upload_view(&self, upload: &Upload) -> Result<UploadView, AppError> {
        let received = self
            .files()
            .received(upload.id)
            .await
            .map_err(|error| AppError::Internal(error.to_string()))?;
        Ok(UploadView {
            id: upload.id,
            size: bytes_of(upload.size),
            offset: received,
            part_bytes: PART_BYTES as u64,
        })
    }
}

/// Starts an upload of a file to an issue, or to a comment under it.
///
/// # Errors
/// `resource.not-found` for an issue or comment that does not exist or that the person may not
/// see, `access.forbidden` without the right to add files there, `request.invalid` for a name
/// that is no file name or a file without bytes, `file.too-big` for a file over the limit of the
/// project, `file.type-blocked` for a type the organization never accepts, `limit.reached` when
/// the person has too many uploads open or the issue holds as many files as it may.
pub async fn start_upload<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: StartUploadQuery,
) -> Result<Authorized<UploadView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (issue, held) = ctx
        .upload_target(&actor, &input.issue, input.comment)
        .await?;
    ctx.ensure_agent_runs_on(&actor, issue.id).await?;
    let target = UploadTarget::Issue {
        issue: issue.id,
        comment: input.comment,
    };
    let view = ctx
        .open_upload(
            &actor,
            target,
            issue.project,
            &input.name,
            input.size,
            || ctx.room_for_one_more_file(issue.id),
        )
        .await?;
    Ok(held.authorize(view))
}

impl<S: AuthStore> Ctx<'_, S> {
    /// Opens an upload of `actor` for `target` in `project`: the name is cut to a file name, the
    /// size and the type the name says are judged against the limits of the project, `room` is asked
    /// whether the target takes one more file, and the person may have only so many uploads open.
    ///
    /// # Errors
    /// `request.invalid` for a name that is no file name or a file without bytes, `file.too-big`,
    /// `file.type-blocked`, what `room` answers, `limit.reached` for too many open uploads.
    pub(crate) async fn open_upload<Room>(
        &self,
        actor: &Actor,
        target: UploadTarget,
        project: ProjectId,
        name: &str,
        size: u64,
        room: impl FnOnce() -> Room,
    ) -> Result<UploadView, AppError>
    where
        Room: Future<Output = Result<(), AppError>>,
    {
        let name = clean_file_name(name).ok_or(ErrorCode::InvalidRequest)?;
        let declared = i64::try_from(size).map_err(|_| ErrorCode::InvalidRequest)?;
        if declared == 0 {
            return Err(ErrorCode::InvalidRequest.into());
        }
        let limits = self.file_limits(project).await?;
        if size > limits.max_bytes {
            return Err(ErrorCode::FileTooBig.into());
        }
        if limits.blocks(&name, None) {
            return Err(ErrorCode::FileTypeBlocked.into());
        }
        room().await?;
        let now = self.now();
        let upload = Upload {
            id: UploadId::generate(&mut self.ids())
                .map_err(|error| AppError::Internal(error.to_string()))?,
            issue: None,
            comment: None,
            project: None,
            folder: None,
            document: None,
            person: actor.person.id,
            name,
            size: declared,
            created_at: now,
            updated_at: now,
        }
        .for_target(target);
        let started = self
            .store()
            .try_insert_upload(&upload, OPEN_UPLOADS_MAX as u64, OPEN_UPLOADS_BYTES_MAX)
            .await
            .map_err(|error| internal::<S>(&error))?;
        if !started {
            return Err(ErrorCode::LimitReached.into());
        }
        if let Err(error) = self.files().begin_upload(upload.id).await {
            self.drop_upload(upload.id).await;
            return Err(AppError::Internal(error.to_string()));
        }
        self.upload_view(&upload).await
    }
}

/// How far an upload is, so an interrupted one goes on from there.
///
/// # Errors
/// `resource.not-found` for an upload that is not the person's or is gone.
pub async fn upload_state<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: UploadStateQuery,
) -> Result<Authorized<UploadView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let upload = ctx.own_upload(&actor, input.upload).await?;
    let (_, held) = ctx.upload_place_or_end(&actor, &upload).await?;
    let view = ctx.upload_view(&upload).await?;
    Ok(held.authorize(view))
}

/// Adds the next part of an upload. It must start where the server's copy ends; the first part
/// also shows what the file really is.
///
/// # Errors
/// `resource.not-found` for an upload that is not the person's or is gone, `access.forbidden` when
/// the person may not add files there any more (the upload then ends), `request.invalid` for an empty part, a part that is
/// too big or that goes past the size the upload started with, `file.wrong-part` for a part that
/// does not start where the file stands (the answer to `upload_state` says where), and
/// `file.type-blocked` when the content is of a type the organization never accepts: the upload
/// is then gone, and `file.no-room` when the disk would be left with less room than it keeps free.
pub async fn send_part<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: SendPartQuery,
) -> Result<Authorized<UploadView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let upload = ctx.own_upload(&actor, input.upload).await?;
    let (project, held) = ctx.upload_place_or_end(&actor, &upload).await?;
    let length = u64::try_from(input.bytes.len()).unwrap_or(u64::MAX);
    let end = input.offset.checked_add(length);
    if length == 0
        || input.bytes.len() > PART_BYTES
        || end.is_none_or(|end| end > bytes_of(upload.size))
    {
        return Err(ErrorCode::InvalidRequest.into());
    }
    if !ctx
        .files()
        .has_room(length)
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?
    {
        return Err(ErrorCode::FileNoRoom.into());
    }
    if input.offset == 0 {
        let limits = ctx.file_limits(project).await?;
        let sniffed = ctx.files().sniff(&input.bytes);
        if limits.blocks(&upload.name, Some(&sniffed)) {
            ctx.drop_upload(upload.id).await;
            return Err(ErrorCode::FileTypeBlocked.into());
        }
    }
    match ctx
        .files()
        .write_part(upload.id, input.offset, input.bytes)
        .await
    {
        Ok(_) => {}
        Err(PartError::OutOfOrder { .. }) => return Err(ErrorCode::FileWrongPart.into()),
        Err(PartError::Io(error)) => return Err(AppError::Internal(error.to_string())),
    }
    ctx.store()
        .touch_upload(upload.id, ctx.now())
        .await
        .map_err(|error| internal::<S>(&error))?;
    let view = ctx.upload_view(&upload).await?;
    Ok(held.authorize(view))
}

/// Throws an unfinished upload away.
///
/// # Errors
/// `resource.not-found` for an upload that is not the person's or is gone.
pub async fn cancel_upload<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: CancelUploadQuery,
) -> Result<crate::auth::Done, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let upload = ctx.own_upload(&actor, input.upload).await?;
    ctx.drop_upload(upload.id).await;
    Ok(crate::auth::Done)
}

/// Where the preview of a file of this type starts: on its way when the type has one, none
/// otherwise. It depends on the type only, the same for a file that is new and for one that is
/// stored already.
pub(crate) fn first_preview_status(media_type: &MediaType) -> PreviewStatus {
    if PreviewKind::of_media_type(media_type).is_some() {
        PreviewStatus::Pending
    } else {
        PreviewStatus::Without
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The first status of the preview of an attachment that `person` adds: `wanted`, unless the
    /// person added [`PREVIEWS_PER_PERSON_MAX`] files in the last [`PREVIEW_WINDOW`] already; then
    /// none, so nobody can keep the previews of the others waiting. The file can still be
    /// downloaded.
    pub(crate) async fn preview_allowed(
        &self,
        person: UserId,
        wanted: PreviewStatus,
        now: Timestamp,
    ) -> Result<PreviewStatus, AppError> {
        if wanted != PreviewStatus::Pending {
            return Ok(wanted);
        }
        let since = now
            .checked_sub(PREVIEW_WINDOW)
            .map_err(|error| AppError::Internal(error.to_string()))?;
        let added = self
            .store()
            .files_added_since(person, since)
            .await
            .map_err(|error| internal::<S>(&error))?;
        Ok(if added >= PREVIEWS_PER_PERSON_MAX {
            PreviewStatus::Without
        } else {
            PreviewStatus::Pending
        })
    }
}

/// The row of a file that has just been put together.
pub(crate) fn stored_file_of(inspected: Inspected, now: Timestamp) -> StoredFile {
    let preview = first_preview_status(&inspected.sniffed.media_type);
    StoredFile {
        hash: inspected.hash,
        size: i64::try_from(inspected.size).unwrap_or(i64::MAX),
        media_type: inspected.sniffed.media_type,
        preview,
        created_at: now,
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// Reads the whole upload and judges it: all bytes must be there, within the limit of the
    /// project, of a type the organization accepts. An upload that fails the limit or the type is
    /// thrown away.
    pub(crate) async fn inspect_to_finish(
        &self,
        upload: &Upload,
        project: ProjectId,
    ) -> Result<Inspected, AppError> {
        let received = self
            .files()
            .received(upload.id)
            .await
            .map_err(|error| AppError::Internal(error.to_string()))?;
        if received != bytes_of(upload.size) {
            return Err(ErrorCode::FileIncomplete.into());
        }
        let limits = self.file_limits(project).await?;
        let inspected = self
            .files()
            .inspect_upload(upload.id)
            .await
            .map_err(|error| AppError::Internal(error.to_string()))?;
        if inspected.size != bytes_of(upload.size) {
            return Err(ErrorCode::FileIncomplete.into());
        }
        if inspected.size > limits.max_bytes {
            self.drop_upload(upload.id).await;
            return Err(ErrorCode::FileTooBig.into());
        }
        if limits.blocks(&upload.name, Some(&inspected.sniffed)) {
            self.drop_upload(upload.id).await;
            return Err(ErrorCode::FileTypeBlocked.into());
        }
        Ok(inspected)
    }
}

/// Finishes an upload: the whole file is read once, its real type is judged, and the file becomes
/// an attachment of the issue or the comment. A file that is stored already is not stored again.
///
/// While the virus check is on, new content waits for its check: its job is queued with the
/// attachment, and the preview waits until the check finds the file clean. Content that is stored
/// already keeps the state of its check, so content that was held back is held back at once, and
/// the person who added it and the administrators are told again (ADR-0052, decision 2).
///
/// # Errors
/// As for `send_part`, and `file.incomplete` when not all bytes are there, `file.too-big` and
/// `file.type-blocked` for what the whole file shows (the upload is then gone).
pub async fn finish_upload<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FinishUpload,
) -> Result<Authorized<AttachmentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let upload = ctx.own_upload(&actor, input.upload).await?;
    let (issue, held) = ctx.issue_upload_or_end(&actor, &upload).await?;
    if let Err(error) = ctx.room_for_one_more_file(issue.id).await {
        // An issue that is full ends the upload: it would only go on counting as an open one.
        ctx.drop_upload(upload.id).await;
        return Err(error);
    }
    let inspected = ctx.inspect_to_finish(&upload, issue.project).await?;
    // The file is held from the moment its bytes are put into the store until its attachment is
    // there, so the daily clean-up cannot take the bytes of a file that nothing points to yet.
    let _hold = ctx.files().hold(inspected.hash).await;
    // The bytes go into the store first: an attachment always has its file.
    ctx.files()
        .keep_upload(upload.id, inspected.hash)
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?;
    let check = ctx.check_of_new(inspected.hash).await?;
    let (state, held_back) = (check.state(), check.held_back().is_some());
    let now = ctx.now();
    let mut ids = ctx.ids();
    let mut attachment = Attachment {
        id: AttachmentId::generate(&mut ids)
            .map_err(|error| AppError::Internal(error.to_string()))?,
        issue: issue.id,
        comment: upload.comment,
        file: inspected.hash,
        name: upload.name.clone(),
        added_by: actor.person.id,
        added_at: now,
        deleted_at: None,
        preview: ctx
            .preview_allowed(
                actor.person.id,
                first_preview_status(&inspected.sniffed.media_type),
                now,
            )
            .await?,
        version: FIRST_VERSION,
    };
    attachment.preview = check.preview_of(attachment.preview);
    let job = JobId::generate(&mut ids).map_err(|error| AppError::Internal(error.to_string()))?;
    let file = stored_file_of(inspected, now);
    let mut events = vec![ctx.event(
        by(actor.person.id),
        entity(RecordKind::Attachment, attachment.id),
        crate::event_members::attachment_added(&attachment, &file),
    )?];
    if let Some(known) = check.held_back() {
        events.push(ctx.held_back_event(FileOf::Attachment(&attachment), known)?);
    }
    let (stored_attachment, stored_file) = (attachment.clone(), file.clone());
    let (upload_id, issue_id) = (upload.id, issue.id);
    let (queue, payload) = (
        JobKind::PreviewFile.name()?,
        super::jobs::preview_payload(attachment.id),
    );
    let why = Why::default();
    let stopped = why.clone();
    let made = ctx
        .store()
        .record_changes(&events, move |transaction| {
            Box::pin(async move {
                if !S::delete_upload(transaction, upload_id).await? {
                    return Err(stopped.stop::<S>(ErrorCode::NotFound));
                }
                // The limit of the issue is judged again here, under the lock of the issue, so two
                // finishes at the same moment cannot both take the last place.
                S::lock_issue_files(transaction, issue_id).await?;
                if S::attachment_count_in_change(transaction, issue_id).await?
                    >= ATTACHMENTS_PER_ISSUE_MAX as u64
                {
                    return Err(stopped.stop::<S>(ErrorCode::LimitReached));
                }
                S::insert_stored_file(transaction, &stored_file).await?;
                check.start::<S>(transaction, now).await?;
                S::insert_attachment(transaction, &stored_attachment).await?;
                // Every attachment has a job of its own, also one of a file that is stored
                // already: the job may find the preview made, but only when it runs, so the
                // answer of this call is the same for a new file and for one that exists.
                if check.previews_now(stored_attachment.preview) {
                    S::enqueue_job(transaction, job, &queue, &payload, now, now).await?;
                }
                Ok(())
            })
        })
        .await
        .map_err(|error| why.answer::<S>(&error, ErrorCode::NotFound));
    if let Err(error) = made {
        // The last place was taken while this upload was being finished: the upload ends, and the
        // bytes of its file go too when nothing else points to them.
        if matches!(error, AppError::Refused(ErrorCode::LimitReached)) {
            ctx.end_refused_finish(&upload, file.hash).await;
        }
        return Err(error);
    }
    if held_back {
        ctx.after_held_back(FileOf::Attachment(&attachment)).await?;
    }
    let stored = ctx
        .store()
        .stored_file(file.hash)
        .await
        .map_err(|error| internal::<S>(&error))?
        .unwrap_or(file);
    let view = ctx
        .attachment_view(&actor, &held, &issue, &attachment, &stored, state)
        .await?;
    Ok(held.authorize(view))
}
