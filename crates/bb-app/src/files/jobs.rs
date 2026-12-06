//! The jobs of files (ADR-0032 §1 and §4, ADR-0017): the preview of a new file, and the daily
//! clean-up of what nothing needs any more.

use bb_core::files::{LinkedFile, PreviewKind, PreviewStatus, UNFINISHED_KEPT};
use bb_core::keeping::{KeepKind, Step};
use bb_core::security_log::Digest;
use bb_core::settings::FILES_PDF_PREVIEWS;
use serde_json::{Value, json};

use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::keeping::KEEP_STEP_ROWS;

/// The member of the payload of a preview job that names the attachment.
const ATTACHMENT_MEMBER: &str = "attachment";

/// The member of the payload of a preview job that names the version of a document.
const DOCUMENT_VERSION_MEMBER: &str = "document_version";

/// The payload of the job that makes the preview of the file of this attachment or version of a
/// document.
pub(crate) fn preview_payload(file: impl Into<LinkedFile>) -> Value {
    match file.into() {
        LinkedFile::Attachment(id) => json!({ ATTACHMENT_MEMBER: id.to_string() }),
        LinkedFile::DocumentVersion(id) => json!({ DOCUMENT_VERSION_MEMBER: id.to_string() }),
    }
}

/// The attachment or version a preview job names.
fn previewed_of(payload: &Value) -> Result<LinkedFile, AppError> {
    let member = |name: &str| payload.get(name).and_then(Value::as_str);
    let read = match (member(ATTACHMENT_MEMBER), member(DOCUMENT_VERSION_MEMBER)) {
        (Some(text), None) => text.parse().ok().map(LinkedFile::Attachment),
        (None, Some(text)) => text.parse().ok().map(LinkedFile::DocumentVersion),
        _ => None,
    };
    read.ok_or(AppError::Refused(bb_core::ErrorCode::InvalidRequest))
}

/// The most issues one step of the clean-up deletes for good: each takes its comments, files,
/// history and events along, so a step takes fewer issues than rows to stay one short write. The
/// saved searches, dashboards and releases of the trash take their parts and events along too, and
/// a step takes as many of them.
pub(crate) const TRASH_STEP_ISSUES: u64 = KEEP_STEP_ROWS / 10;

/// What a clean-up removed, for the log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cleaned {
    /// Issues that were in the trash for good.
    pub(crate) issues: u64,
    /// Unfinished uploads that were thrown away.
    pub(crate) uploads: usize,
    /// Attachments that were in the trash for good.
    pub(crate) attachments: u64,
    /// Saved searches, dashboards and releases that were in the trash for good.
    pub(crate) records: u64,
    /// Folders and documents that were in the trash for good, with their versions.
    pub(crate) documents: u64,
    /// Files that nothing pointed to.
    pub(crate) files: usize,
}

impl Cleaned {
    /// The clean-up as a step of the shape of deleting (`keeping`): another step follows when a
    /// part took as many rows as it was allowed.
    pub(crate) fn step(self) -> Step {
        let rows =
            |count: usize| Step::of(u64::try_from(count).unwrap_or(u64::MAX), KEEP_STEP_ROWS);
        rows(self.uploads)
            .and(Step::of(self.issues, TRASH_STEP_ISSUES))
            .and(Step::of(self.attachments, KEEP_STEP_ROWS))
            .and(Step::of(self.records, TRASH_STEP_ISSUES))
            .and(Step::of(self.documents, TRASH_STEP_ISSUES))
            .and(rows(self.files))
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The file of an attachment or a version of a document, with the preview state of its own;
    /// none when it is gone (or the version is of a page).
    async fn previewed(
        &self,
        target: LinkedFile,
    ) -> Result<Option<(Digest, PreviewStatus)>, AppError> {
        let failed = |error| internal::<S>(&error);
        Ok(match target {
            LinkedFile::Attachment(id) => self
                .store()
                .attachment(id)
                .await
                .map_err(failed)?
                .map(|attachment| (attachment.file, attachment.preview)),
            LinkedFile::DocumentVersion(id) => self
                .store()
                .document_version(id)
                .await
                .map_err(failed)?
                .and_then(|version| version.file.map(|file| (file, version.preview))),
        })
    }

    /// Sets the preview state of the attachment or version itself.
    pub(super) async fn set_previewed(
        &self,
        target: LinkedFile,
        state: PreviewStatus,
    ) -> Result<(), AppError> {
        let failed = |error| internal::<S>(&error);
        match target {
            LinkedFile::Attachment(id) => self.store().set_attachment_preview(id, state).await,
            LinkedFile::DocumentVersion(id) => self.store().set_version_preview(id, state).await,
        }
        .map_err(failed)?;
        Ok(())
    }

    /// One step of the job that makes the preview of an attachment or of the file of a version of
    /// a document. The preview of a file that has one already is taken as the record's own state,
    /// only now, when the job runs; otherwise it is created in a process of its own. A file that
    /// cannot be previewed ends up without one, and that is no failure of the job. Doing it twice
    /// does the same.
    pub(crate) async fn run_preview_step(&self, payload: &Value) -> Result<(), AppError> {
        let target = previewed_of(payload)?;
        let Some((hash, PreviewStatus::Pending)) = self.previewed(target).await? else {
            return Ok(());
        };
        let Some(file) = self
            .store()
            .stored_file(hash)
            .await
            .map_err(|error| internal::<S>(&error))?
        else {
            return Ok(());
        };
        let state = match (file.preview, PreviewKind::of_media_type(&file.media_type)) {
            // Made before, for another record of this content, or tried and failed.
            (known @ (PreviewStatus::Ready | PreviewStatus::Without), _) => known,
            // An organization may keep to pictures (ADR-0032 §4): a PDF gets no preview then.
            (PreviewStatus::Pending, Some(PreviewKind::Pdf)) if !self.pdf_previews_on().await? => {
                PreviewStatus::Without
            }
            (PreviewStatus::Pending, Some(kind)) => {
                // Made without the hold of the file, which the uploads and the clean-up of every
                // file with the same first byte share: a preview may take seconds. The file store
                // holds it for moving the preview into place, and the status is set under it.
                let made = self
                    .files()
                    .create_preview(hash, kind)
                    .await
                    .map_err(|error| AppError::Internal(error.to_string()))?;
                let _hold = self.files().hold(hash).await;
                self.store()
                    .set_preview_status(hash, made)
                    .await
                    .map_err(|error| internal::<S>(&error))?;
                made
            }
            (PreviewStatus::Pending, None) => PreviewStatus::Without,
        };
        self.set_previewed(target, state).await
    }

    /// Whether the organization lets PDF files have previews.
    async fn pdf_previews_on(&self) -> Result<bool, AppError> {
        Ok(self.setting_layers_of(None).await?.yes(&FILES_PDF_PREVIEWS))
    }

    /// The end of a preview job that failed for good: the attachment or version has no preview,
    /// and the file has none either while nobody made one, so no other record of it tries the
    /// same again.
    pub(crate) async fn preview_gave_up(&self, payload: &Value) -> Result<(), AppError> {
        let target = previewed_of(payload)?;
        let Some((hash, _)) = self.previewed(target).await? else {
            return Ok(());
        };
        self.set_previewed(target, PreviewStatus::Without).await?;
        if let Some(file) = self
            .store()
            .stored_file(hash)
            .await
            .map_err(|error| internal::<S>(&error))?
            && file.preview == PreviewStatus::Pending
        {
            self.store()
                .set_preview_status(hash, PreviewStatus::Without)
                .await
                .map_err(|error| internal::<S>(&error))?;
        }
        Ok(())
    }

    /// One step of the daily clean-up: unfinished uploads a day after their last part, issues,
    /// attachments, saved searches, dashboards and releases that stayed in the trash past its keep
    /// period with their events (at most [`TRASH_STEP_ISSUES`] issues, and as many of the others),
    /// the folders and documents past the period of the trash of documents with their versions (as
    /// many again), and the files that no attachment or version points to, at most
    /// [`KEEP_STEP_ROWS`] of the others. The rows of the history are made from the events first, so
    /// a deleted file keeps its rows, without its name (M4-F93). The row of a file goes first, in one
    /// statement that looks for an attachment again, so a file that somebody added at the same
    /// moment is kept; the bytes go after it.
    pub(crate) async fn clean_up_files(&self) -> Result<Cleaned, AppError> {
        let mut cleaned = Cleaned::default();
        self.catch_up_history().await?;
        let unfinished_before = self
            .now()
            .checked_sub(UNFINISHED_KEPT)
            .map_err(|error| AppError::Internal(error.to_string()))?;
        let trashed_before = self.keep_cutoff(KeepKind::Trash).await?;
        let stale = self
            .store()
            .uploads_untouched_since(unfinished_before, KEEP_STEP_ROWS)
            .await
            .map_err(|error| internal::<S>(&error))?;
        for upload in &stale {
            self.drop_upload(upload.id).await;
        }
        cleaned.uploads = stale.len();
        cleaned.issues = self
            .store()
            .purge_trashed_issues(trashed_before, TRASH_STEP_ISSUES)
            .await
            .map_err(|error| internal::<S>(&error))?;
        cleaned.attachments = self
            .store()
            .purge_trashed_attachments(trashed_before, KEEP_STEP_ROWS)
            .await
            .map_err(|error| internal::<S>(&error))?;
        // After the issues: a release an issue named goes once the issue is gone.
        cleaned.records = self
            .store()
            .purge_trashed_records(trashed_before, TRASH_STEP_ISSUES)
            .await
            .map_err(|error| internal::<S>(&error))?;
        // Before the files: a file goes once no version of a document points to it.
        // A document inside the keep period of its project's documents stays, hidden (ADR-0051,
        // decision 11).
        let documents_before = self.keep_cutoff(KeepKind::DocumentTrash).await?;
        cleaned.documents = self
            .purge_documents_trash(documents_before, TRASH_STEP_ISSUES)
            .await?;
        let loose = self
            .store()
            .unreferenced_files(KEEP_STEP_ROWS)
            .await
            .map_err(|error| internal::<S>(&error))?;
        for file in &loose {
            if self.drop_file_if_unused(file.hash).await? {
                cleaned.files += 1;
            }
        }
        Ok(cleaned)
    }

    /// Deletes a stored file, its row and its bytes, when nothing points to it any more; whether
    /// it did. The row and the bytes go while the file is held, so a file that is being added at
    /// this moment keeps its bytes. A failure to remove the bytes is logged: the clean-up finds
    /// nothing of them again, and the backup check reports bytes without a row.
    ///
    /// # Errors
    /// The error of the store.
    pub(crate) async fn drop_file_if_unused(&self, hash: Digest) -> Result<bool, AppError> {
        let _hold = self.files().hold(hash).await;
        let gone = self
            .store()
            .delete_unreferenced_file(hash)
            .await
            .map_err(|error| internal::<S>(&error))?;
        if gone && let Err(error) = self.files().delete(hash).await {
            tracing::warn!(cause = %error, "the bytes of a deleted file could not be removed");
        }
        Ok(gone)
    }
}
