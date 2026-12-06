//! The text inside the files of documents for search (DOC-05, ADR-0016, amendment 2026-12-04): the
//! job `documents.read-text` gives a stored content to the child process of the previews, which
//! reads the text of a PDF or of a plain-text file, and keeps what it gives back, once for each
//! content; keeping it makes the rows of the index of the documents that point to it again. Only a
//! file that may be given is read (ADR-0052, decision 3): one that waits for its check is read when
//! the check finds it clean, and one that is held back never.

use bb_core::file_check::CheckState;
use bb_core::files::{StoredFile, TextKind};
use bb_core::id::{IdSource, JobId};
use bb_core::security_log::Digest;
use bb_core::technical::TechnicalName;
use bb_core::text_index::FileText;
use jiff::Timestamp;
use serde_json::{Value, json};

use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::jobs::JobKind;

/// The member of the payload of the job that names the stored content.
const CONTENT_MEMBER: &str = "content";

/// The job that reads the text of this stored content.
fn read_text_job(hash: Digest) -> Result<(TechnicalName, Value), AppError> {
    Ok((
        JobKind::ReadDocumentText.name()?,
        json!({ CONTENT_MEMBER: bb_core::hex::encode(hash.as_bytes()) }),
    ))
}

/// The content a job names.
fn content_of(payload: &Value) -> Result<Digest, AppError> {
    payload
        .get(CONTENT_MEMBER)
        .and_then(Value::as_str)
        .and_then(bb_core::hex::decode::<32>)
        .and_then(|bytes| Digest::from_slice(&bytes))
        .ok_or(AppError::Refused(bb_core::ErrorCode::InvalidRequest))
}

/// A job of the queue: its ID, its kind and its payload.
pub(crate) type QueuedJob = (JobId, TechnicalName, Value);

/// Queues the reading of the text of each file of the newest version of a document that has none:
/// the files uploaded before the text of files was read for search, and any whose job was lost. A
/// file that may not be given, or whose type has no text, is left by its job. The one function the
/// rebuild of a start and `bugaboo search-index rebuild` call; it needs the store, not a request.
///
/// # Errors
/// An internal error when the store fails.
pub async fn queue_missing_texts<S: AuthStore>(
    store: &S,
    ids: &mut impl IdSource,
    now: Timestamp,
) -> Result<(), AppError> {
    let missing = store
        .newest_files_without_text()
        .await
        .map_err(|error| internal::<S>(&error))?;
    for hash in missing {
        let (kind, payload) = read_text_job(hash)?;
        let id = JobId::generate(ids).map_err(|error| AppError::Internal(error.to_string()))?;
        store
            .queue_job(id, &kind, &payload, now, now)
            .await
            .map_err(|error| internal::<S>(&error))?;
    }
    Ok(())
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The job that reads the text of a file just added, for the change that adds it: when its
    /// real type has text that search reads and it may be given now.
    pub(crate) fn text_job_for(
        &self,
        given: bool,
        file: &StoredFile,
    ) -> Result<Option<QueuedJob>, AppError> {
        if !given || TextKind::of_media_type(&file.media_type).is_none() {
            return Ok(None);
        }
        let (kind, payload) = read_text_job(file.hash)?;
        let id = JobId::generate(&mut self.ids())
            .map_err(|error| AppError::Internal(error.to_string()))?;
        Ok(Some((id, kind, payload)))
    }

    /// Queues the reading of the text of a content whose real type has text that search reads,
    /// outside a change: after the check found waiting content clean.
    pub(crate) async fn queue_text_read(&self, hash: Digest) -> Result<(), AppError> {
        let (kind, payload) = read_text_job(hash)?;
        let id = JobId::generate(&mut self.ids())
            .map_err(|error| AppError::Internal(error.to_string()))?;
        self.store()
            .queue_job(id, &kind, &payload, self.now(), self.now())
            .await
            .map_err(|error| internal::<S>(&error))
    }

    /// One step of the job that reads the text of a stored content: nothing when its text was read
    /// already, when it is gone, when its type has no text search reads, or when it may not be
    /// given now. A file that gives no text is kept as one without, so it is not read again. Doing
    /// it twice does the same.
    pub(crate) async fn run_read_text_step(&self, payload: &Value) -> Result<(), AppError> {
        let hash = content_of(payload)?;
        let failed = |error| internal::<S>(&error);
        if self
            .store()
            .file_text(hash)
            .await
            .map_err(failed)?
            .is_some()
        {
            return Ok(());
        }
        let Some(file) = self.store().stored_file(hash).await.map_err(failed)? else {
            return Ok(());
        };
        let Some(kind) = TextKind::of_media_type(&file.media_type) else {
            return Ok(());
        };
        if !CheckState::of(self.check_of(hash).await?.as_ref()).is_given() {
            return Ok(());
        }
        let text = self
            .files()
            .read_text(hash, kind)
            .await
            .map_err(|error| AppError::Internal(error.to_string()))?;
        self.keep_file_text(hash, text).await
    }

    /// The end of a job that failed for good: the content is kept as one without text, so no
    /// document of it tries again.
    pub(crate) async fn read_text_gave_up(&self, payload: &Value) -> Result<(), AppError> {
        self.keep_file_text(content_of(payload)?, None).await
    }

    async fn keep_file_text(&self, hash: Digest, text: Option<String>) -> Result<(), AppError> {
        self.store()
            .store_file_text(&FileText {
                hash,
                text,
                read_at: self.now(),
            })
            .await
            .map_err(|error| internal::<S>(&error))
    }
}
