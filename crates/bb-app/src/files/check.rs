//! The virus check of stored files (ATT-05, ADR-0052): the one place that decides whether a file
//! may be given, the job `files.check` that checks a new content and tries again after a wait that
//! doubles up to an hour, the round that checks the files stored before the check was switched on,
//! and what follows from an answer (a preview for a clean file; for a harmful one the security log,
//! the person who added it and the administrators).
//!
//! A scanner that does not answer, answers late or answers anything but clean or found leaves the
//! file where it is: a waiting file goes on waiting (fail closed), and the files that wait and why
//! are on the status page and the page of the setting.

use bb_core::ErrorCode;
use bb_core::document::DocumentVersion;
use bb_core::event::{Actor, DomainEvent, RecordKind};
use bb_core::file_check::{
    CheckProblem, CheckState, FileCheck, STORED_BEFORE_STEP_FILES, ScannerAddress, ScannerText,
    next_wait,
};
use bb_core::files::{Attachment, LinkTarget, LinkedFile, PreviewStatus};
use bb_core::id::JobId;
use bb_core::keeping::Step;
use bb_core::security_log::Digest;
use bb_core::settings::FILES_VIRUS_CHECK;
use bb_core::sign_in::SecurityAction;
use bb_core::technical::TechnicalName;
use jiff::{SignedDuration, Timestamp};
use serde_json::{Value, json};

use super::scanner::ScanAnswer;
use crate::auth::{AppError, AuthStore, Ctx, entity, fixed_entity, internal, set_to};
use crate::jobs::JobKind;

/// The member of the payload of a check job that names the content, by its hash.
const FILE_MEMBER: &str = "file";
/// The member of the payload of a check job that says how long the try before it waited, in
/// seconds; missing for the first try.
const WAIT_MEMBER: &str = "wait";

/// The fields of the events of the check. Named once: the reader of the notifications looks for
/// them.
pub(crate) mod member {
    /// The new state of the content of an attachment.
    pub(crate) const STATE: &str = "state";
    /// The name the scanner gave what it found.
    pub(crate) const FINDING: &str = "finding";
    /// The document of a version whose content is held back.
    pub(crate) const DOCUMENT: &str = "document";
    /// How many files wait for their check, in the notice to the administrators.
    pub(crate) const WAITING: &str = "waiting";
    /// Why they wait.
    pub(crate) const PROBLEM: &str = "problem";
}

/// The record of the notice that files wait for their check: one fixed record.
const WAITING_RECORD: &str = "waiting";

/// The payload of the job that checks a content, after a try that waited `wait`.
fn check_payload(hash: Digest, wait: Option<SignedDuration>) -> Value {
    let mut payload = json!({ FILE_MEMBER: bb_core::hex::encode(hash.as_bytes()) });
    if let Some(wait) = wait {
        payload[WAIT_MEMBER] = json!(wait.as_secs());
    }
    payload
}

/// The content and the wait a check job names.
fn content_of(payload: &Value) -> Result<(Digest, Option<SignedDuration>), AppError> {
    let hash = payload
        .get(FILE_MEMBER)
        .and_then(Value::as_str)
        .and_then(bb_core::hex::decode::<32>)
        .and_then(|bytes| Digest::from_slice(&bytes))
        .ok_or(AppError::Refused(ErrorCode::InvalidRequest))?;
    let wait = payload
        .get(WAIT_MEMBER)
        .and_then(Value::as_i64)
        .map(SignedDuration::from_secs);
    Ok((hash, wait))
}

/// What a file of this state answers to whoever asks for it, when it may not be given: the one
/// rule of [`CheckState::is_given`], in the words of the API.
pub(crate) const fn refusal(state: CheckState) -> Option<ErrorCode> {
    if state.is_given() {
        None
    } else if matches!(state, CheckState::HeldBack) {
        Some(ErrorCode::FileHeldBack)
    } else {
        Some(ErrorCode::FileWaitingForCheck)
    }
}

/// The check of a file that is being added (ADR-0052, decision 2): what is known of its content,
/// and the try of the job while the check is on.
pub(crate) struct CheckOfNew {
    hash: Digest,
    known: Option<FileCheck>,
    /// The job of the first try, while the check is on.
    job: Option<(JobId, TechnicalName, Value)>,
}

impl CheckOfNew {
    /// Where the check of the file stands once it is added: what its content has, or waiting while
    /// the check is on, or unchecked.
    pub(crate) fn state(&self) -> CheckState {
        match (&self.known, &self.job) {
            (Some(known), _) => known.state,
            (None, Some(_)) => CheckState::Waiting,
            (None, None) => CheckState::Unchecked,
        }
    }

    /// The preview an attachment of this content starts with: none for content that is held back.
    pub(crate) fn preview_of(&self, wanted: PreviewStatus) -> PreviewStatus {
        if self.held_back().is_some() {
            PreviewStatus::Without
        } else {
            wanted
        }
    }

    /// Whether the preview job of an attachment that starts with `preview` is queued with it: a
    /// file that may not be given waits with its preview, which the check queues once the file is
    /// clean, and a file that is held back has none.
    pub(crate) fn previews_now(&self, preview: PreviewStatus) -> bool {
        self.state().is_given() && preview == PreviewStatus::Pending
    }

    /// The check of the content, when it is held back already.
    pub(crate) fn held_back(&self) -> Option<&FileCheck> {
        self.known
            .as_ref()
            .filter(|known| known.state == CheckState::HeldBack)
    }

    /// Starts the check inside the change that adds the file: new content waits, and every file
    /// gets a try of its own while the check is on, so clean content is checked again when the
    /// scanner is of another version by now.
    ///
    /// # Errors
    /// The error of the store.
    pub(crate) async fn start<S: AuthStore>(
        &self,
        transaction: &mut S::Transaction,
        now: Timestamp,
    ) -> Result<(), S::Error> {
        let Some((id, kind, payload)) = &self.job else {
            return Ok(());
        };
        S::start_file_check(transaction, &FileCheck::waiting(self.hash)).await?;
        S::enqueue_job(transaction, *id, kind, payload, now, now).await
    }
}

/// What one try of the check of a content came to.
enum Tried {
    /// The scanner answered, clean or found; what follows from it is done.
    Answered,
    /// There was nothing to do: the content is held back already, is gone, or is clean by this
    /// version of the scanner.
    Nothing,
    /// The scanner gave no answer that counts.
    Failed(CheckProblem),
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The address of the scanner while the virus check is on; none while it is off.
    pub(crate) async fn scanner_address(&self) -> Result<Option<ScannerAddress>, AppError> {
        let layers = self.setting_layers_of(None).await?;
        Ok(ScannerAddress::parse(&layers.text(&FILES_VIRUS_CHECK)))
    }

    /// The check of a file that is being added, read before the change that adds it.
    pub(crate) async fn check_of_new(&self, hash: Digest) -> Result<CheckOfNew, AppError> {
        let job = if self.scanner_address().await?.is_some() {
            let id = JobId::generate(&mut self.ids())
                .map_err(|error| AppError::Internal(error.to_string()))?;
            Some((id, JobKind::CheckFile.name()?, check_payload(hash, None)))
        } else {
            None
        };
        Ok(CheckOfNew {
            hash,
            known: self.check_of(hash).await?,
            job,
        })
    }

    /// Where the check of a stored content stands.
    pub(crate) async fn check_of(&self, hash: Digest) -> Result<Option<FileCheck>, AppError> {
        self.store()
            .file_check(hash)
            .await
            .map_err(|error| internal::<S>(&error))
    }

    /// Refuses a file that may not be given: the one place every path that gives a file asks
    /// (download, signed link, preview, the file of a person's data; ADR-0052, decision 3).
    ///
    /// # Errors
    /// `file.waiting-for-check` or `file.held-back`, and the error of the store.
    pub(crate) async fn ensure_given(&self, hash: Digest) -> Result<(), AppError> {
        match refusal(CheckState::of(self.check_of(hash).await?.as_ref())) {
            Some(code) => Err(code.into()),
            None => Ok(()),
        }
    }

    /// One try of the job that checks a content. Nothing while the check is off. A try that gives
    /// no answer that counts queues the next one after a wait twice as long as this one's, up to
    /// an hour, and the first such try among the waiting files tells the administrators.
    pub(crate) async fn run_check_step(&self, payload: &Value) -> Result<(), AppError> {
        let (hash, waited) = content_of(payload)?;
        let Some(address) = self.scanner_address().await? else {
            return Ok(());
        };
        let known = self.check_of(hash).await?;
        let Tried::Failed(problem) = self.try_check(&address, hash, known.clone()).await? else {
            return Ok(());
        };
        tracing::warn!(
            problem = problem.code(),
            "the virus scanner gave no usable answer"
        );
        self.note_failure(hash, known, problem).await?;
        let wait = next_wait(waited);
        let run_at = self
            .now()
            .checked_add(wait)
            .map_err(|error| AppError::Internal(error.to_string()))?;
        let id = JobId::generate(&mut self.ids())
            .map_err(|error| AppError::Internal(error.to_string()))?;
        self.store()
            .queue_job(
                id,
                &JobKind::CheckFile.name()?,
                &check_payload(hash, Some(wait)),
                run_at,
                self.now(),
            )
            .await
            .map_err(|error| internal::<S>(&error))
    }

    /// One step of the round that checks the files stored before the check was switched on, and
    /// any that still wait (their own job may have given up): at most
    /// [`STORED_BEFORE_STEP_FILES`], the oldest first. A scanner that does not answer ends the step;
    /// a file the scanner cannot take stays as it is and is left out of the next steps. Files
    /// stored before stay given while they wait (ADR-0052, decision 6).
    pub(crate) async fn check_stored_files(&self) -> Result<Step, AppError> {
        let Some(address) = self.scanner_address().await? else {
            return Ok(Step::of(0, STORED_BEFORE_STEP_FILES));
        };
        let due = self
            .store()
            .files_to_check(STORED_BEFORE_STEP_FILES)
            .await
            .map_err(|error| internal::<S>(&error))?;
        for hash in &due {
            let known = self.check_of(*hash).await?;
            match self.try_check(&address, *hash, known.clone()).await? {
                Tried::Answered | Tried::Nothing => {}
                Tried::Failed(problem @ (CheckProblem::NoAnswer | CheckProblem::TooLate)) => {
                    self.note_failure(*hash, known, problem).await?;
                    return Ok(Step::of(0, STORED_BEFORE_STEP_FILES));
                }
                Tried::Failed(problem) => self.note_failure(*hash, known, problem).await?,
            }
        }
        Ok(Step::of(
            u64::try_from(due.len()).unwrap_or(u64::MAX),
            STORED_BEFORE_STEP_FILES,
        ))
    }

    /// Checks a content once and does what follows from the answer.
    async fn try_check(
        &self,
        address: &ScannerAddress,
        hash: Digest,
        known: Option<FileCheck>,
    ) -> Result<Tried, AppError> {
        if CheckState::of(known.as_ref()) == CheckState::HeldBack {
            return Ok(Tried::Nothing);
        }
        let failed = |error| internal::<S>(&error);
        if self
            .store()
            .stored_file(hash)
            .await
            .map_err(failed)?
            .is_none()
        {
            return Ok(Tried::Nothing);
        }
        let version = match self.scanner().version(address).await {
            Ok(version) => version,
            Err(problem) => return Ok(Tried::Failed(problem)),
        };
        let clean_by_this_version = known.as_ref().is_some_and(|check| {
            check.state == CheckState::Clean && check.scanner.as_ref() == Some(&version)
        });
        if clean_by_this_version {
            return Ok(Tried::Nothing);
        }
        let Some(body) = self
            .files()
            .open(hash, LinkTarget::File)
            .await
            .map_err(|error| AppError::Internal(error.to_string()))?
        else {
            tracing::error!(
                "a stored file that waits for its check is missing from the file store"
            );
            return Ok(Tried::Nothing);
        };
        let answer = match self.scanner().scan(address, body).await {
            Ok(answer) => answer,
            Err(problem) => return Ok(Tried::Failed(problem)),
        };
        let finding = match answer {
            ScanAnswer::Clean => None,
            ScanAnswer::Found(name) => Some(name),
        };
        let check = FileCheck::answered(hash, finding, version, self.now());
        if check.state == CheckState::HeldBack {
            self.hold_back(&check).await?;
        } else {
            self.store().put_file_check(&check).await.map_err(failed)?;
            self.queue_waiting_previews(hash).await?;
        }
        Ok(Tried::Answered)
    }

    /// Keeps the problem of a try with the content, when the content waits, and tells the
    /// administrators when it is the first problem among the files that wait. Unchecked and clean
    /// content stays given; its problem is kept only so the round of the files stored before does
    /// not try a file the scanner cannot take again and again.
    async fn note_failure(
        &self,
        hash: Digest,
        known: Option<FileCheck>,
        problem: CheckProblem,
    ) -> Result<(), AppError> {
        let state = CheckState::of(known.as_ref());
        if state == CheckState::Clean {
            return Ok(());
        }
        let failed = |error| internal::<S>(&error);
        let before = self.store().waiting_files().await.map_err(failed)?;
        let check = known
            .unwrap_or(FileCheck {
                state,
                ..FileCheck::waiting(hash)
            })
            .failed(problem, self.now());
        self.store().put_file_check(&check).await.map_err(failed)?;
        if state == CheckState::Waiting && before.problem.is_none() {
            self.tell_files_wait(before.count.max(1), problem).await?;
        }
        Ok(())
    }

    /// The notice to the administrators that files wait for their check, and why: an event of the
    /// fixed record of the check, which the reader of the notifications turns into their rows.
    async fn tell_files_wait(&self, count: u64, problem: CheckProblem) -> Result<(), AppError> {
        let event = self.event(
            Actor::System,
            fixed_entity(RecordKind::FileCheck, WAITING_RECORD)?,
            vec![
                set_to(member::WAITING, json!(count)),
                set_to(member::PROBLEM, json!(problem.code())),
            ],
        )?;
        self.store()
            .record_change(&event, |_| Box::pin(async { Ok(()) }))
            .await
            .map_err(|error| internal::<S>(&error))
    }

    /// Holds content back for good: its check, with an event for each attachment and each version
    /// of a document of it that tells the person who added it and the administrators, a line of
    /// the security log for each, and no preview for any of them.
    async fn hold_back(&self, check: &FileCheck) -> Result<(), AppError> {
        let files = self.files_of(check.hash).await?;
        let events = files
            .iter()
            .map(|file| self.held_back_event(file.as_ref(), check))
            .collect::<Result<Vec<_>, _>>()?;
        let stored = check.clone();
        self.store()
            .record_changes(&events, move |transaction| {
                Box::pin(async move { S::hold_back_file(transaction, &stored).await })
            })
            .await
            .map_err(|error| internal::<S>(&error))?;
        for file in &files {
            self.after_held_back(file.as_ref()).await?;
        }
        Ok(())
    }

    /// Queues the reading of the text of a content that may be given now, for search, when a
    /// version of a document has it (DOC-05).
    pub(crate) async fn queue_text_reads_of(&self, hash: Digest) -> Result<(), AppError> {
        let files = self.files_of(hash).await?;
        self.queue_text_read_of(&files, hash).await
    }

    async fn queue_text_read_of(&self, files: &[HeldFile], hash: Digest) -> Result<(), AppError> {
        if files
            .iter()
            .any(|file| matches!(file, HeldFile::Version(_)))
        {
            self.queue_text_read(hash).await?;
        }
        Ok(())
    }

    /// The attachments and the versions of documents whose file is this content.
    async fn files_of(&self, hash: Digest) -> Result<Vec<HeldFile>, AppError> {
        let failed = |error| internal::<S>(&error);
        let attachments = self
            .store()
            .attachments_of_file(hash)
            .await
            .map_err(failed)?;
        let versions = self.store().versions_of_file(hash).await.map_err(failed)?;
        Ok(attachments
            .into_iter()
            .map(HeldFile::Attachment)
            .chain(versions.into_iter().map(HeldFile::Version))
            .collect())
    }

    /// The event that the content of an attachment or of a version of a document is held back.
    pub(crate) fn held_back_event(
        &self,
        file: FileOf<'_>,
        check: &FileCheck,
    ) -> Result<DomainEvent, AppError> {
        let mut changes = vec![
            set_to(member::STATE, json!(CheckState::HeldBack.code())),
            set_to(
                member::FINDING,
                json!(check.finding.as_ref().map(ScannerText::as_str)),
            ),
        ];
        let record = match file {
            FileOf::Attachment(attachment) => entity(RecordKind::FileCheck, attachment.id),
            FileOf::Version(version) => {
                changes.push(set_to(
                    member::DOCUMENT,
                    json!(version.document.to_string()),
                ));
                entity(RecordKind::FileCheck, version.id)
            }
        };
        self.event(Actor::System, record, changes)
    }

    /// What follows for an attachment or a version of held-back content once its event is
    /// written: it gets no preview, and the security log names it (the attachment, or the document)
    /// and the person who added it.
    pub(crate) async fn after_held_back(&self, file: FileOf<'_>) -> Result<(), AppError> {
        if file.preview() == PreviewStatus::Pending {
            self.set_previewed(file.linked(), PreviewStatus::Without)
                .await?;
        }
        let (person, subject) = match file {
            FileOf::Attachment(attachment) => (
                attachment.added_by,
                entity(RecordKind::Attachment, attachment.id),
            ),
            FileOf::Version(version) => (
                version.author,
                entity(RecordKind::Document, version.document),
            ),
        };
        self.note(SecurityAction::FileHeldBack, Some(person), Some(subject))
            .await;
        Ok(())
    }

    /// Queues the previews the attachments and the versions of a content waited for while it
    /// waited for its check, and the reading of its text for search when a document has it
    /// (DOC-05).
    async fn queue_waiting_previews(&self, hash: Digest) -> Result<(), AppError> {
        let kind = JobKind::PreviewFile.name()?;
        let files = self.files_of(hash).await?;
        self.queue_text_read_of(&files, hash).await?;
        for file in files {
            let file = file.as_ref();
            if file.preview() != PreviewStatus::Pending {
                continue;
            }
            let id = JobId::generate(&mut self.ids())
                .map_err(|error| AppError::Internal(error.to_string()))?;
            self.store()
                .queue_job(
                    id,
                    &kind,
                    &super::jobs::preview_payload(file.linked()),
                    self.now(),
                    self.now(),
                )
                .await
                .map_err(|error| internal::<S>(&error))?;
        }
        Ok(())
    }
}

/// A record whose file is a stored content, as the check reads it.
enum HeldFile {
    Attachment(Attachment),
    Version(DocumentVersion),
}

impl HeldFile {
    const fn as_ref(&self) -> FileOf<'_> {
        match self {
            Self::Attachment(attachment) => FileOf::Attachment(attachment),
            Self::Version(version) => FileOf::Version(version),
        }
    }
}

/// An attachment or a version of a document whose file is a stored content.
#[derive(Clone, Copy)]
pub(crate) enum FileOf<'a> {
    /// A file of an issue or a comment.
    Attachment(&'a Attachment),
    /// A file of the documents.
    Version(&'a DocumentVersion),
}

impl FileOf<'_> {
    /// The record a link and a preview job name.
    fn linked(self) -> LinkedFile {
        match self {
            Self::Attachment(attachment) => attachment.id.into(),
            Self::Version(version) => version.id.into(),
        }
    }

    /// Where its own preview is.
    const fn preview(self) -> PreviewStatus {
        match self {
            Self::Attachment(attachment) => attachment.preview,
            Self::Version(version) => version.preview,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn att_05_a_payload_names_the_content_and_the_last_wait() {
        let hash = Digest::from_slice(&[9; 32]).unwrap();
        assert_eq!(
            content_of(&check_payload(hash, None)).unwrap(),
            (hash, None)
        );
        let wait = SignedDuration::from_mins(4);
        assert_eq!(
            content_of(&check_payload(hash, Some(wait))).unwrap(),
            (hash, Some(wait))
        );
        assert!(content_of(&json!({ FILE_MEMBER: "zz" })).is_err());
    }

    #[test]
    fn att_05_only_a_file_that_is_given_has_no_refusal() {
        assert_eq!(refusal(CheckState::Unchecked), None);
        assert_eq!(refusal(CheckState::Clean), None);
        assert_eq!(
            refusal(CheckState::Waiting),
            Some(ErrorCode::FileWaitingForCheck)
        );
        assert_eq!(refusal(CheckState::HeldBack), Some(ErrorCode::FileHeldBack));
    }
}
