//! A page is long text of the editing code (DOC-07, ADR-0019, amendment 2026-12-04): a record that
//! `bb-app` owns, with the one part `page`, saved only under its edit lock with its version and lock
//! token, through its route in `LONG_TEXT_ROUTES`. *… is editing*, *Ask … to finish*, *Edit
//! anyway*, drafts and *Compare and save* are the editing code's own; nothing here repeats them.
//! Each save is a new version with its author, time and change note (DOC-02); a draft is none.

use bb_core::ErrorCode;
use bb_core::document::{Document, DocumentVersion, EntryKind, PAGE_PART};
use bb_core::edit::EditWhat;
use bb_core::event::{DomainEvent, EntityRef, FieldChange, RecordKind};
use bb_core::files::PreviewStatus;
use bb_core::id::{DocumentId, DocumentVersionId, FolderId, IssueId, LockToken, UserId};
use bb_core::technical::TechnicalName;
use bb_core::version::{FIRST_VERSION, Version, counted_up, next};
use bb_policy::{Authorized, Permission, Place};

use super::place::Entry;
use super::place::{Reached, Seen};
use super::types::{DocumentView, SavePage};
use super::write::{member, note_of, version_changes};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, by, entity, internal};
use crate::editing::{RecordFacts, TextSave, Written};
use crate::input::clean_long_text;

/// The text of a page as it is kept: empty, or a long text (`request.invalid` otherwise).
pub(crate) fn page_text(text: &str) -> Result<String, AppError> {
    if text.trim().is_empty() {
        Ok(String::new())
    } else {
        clean_long_text(text)
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The document a record of the editing code names, when it is a page outside the trash that
    /// `person` sees; with its place. None otherwise: a page the person may not see is no page for
    /// them.
    async fn page_of(
        &self,
        person: UserId,
        record: &EntityRef,
    ) -> Result<Option<(Document, Place)>, AppError> {
        if record.kind != RecordKind::Document.into() {
            return Ok(None);
        }
        let Ok(id) = DocumentId::from_bytes(record.id.to_bytes()) else {
            return Ok(None);
        };
        let Some(document) = self
            .store()
            .document_by_id(id)
            .await
            .map_err(|error| internal::<S>(&error))?
            .filter(|document| document.kind == EntryKind::Page && document.deleted_at.is_none())
        else {
            return Ok(None);
        };
        let place = Place::Project(document.project);
        let document = Entry::Document(document);
        if !self.person_sees(person, &document).await? {
            return Ok(None);
        }
        let Entry::Document(document) = document else {
            return Ok(None);
        };
        Ok(Some((document, place)))
    }

    /// The facts of a page for the editing code: where it sits, its version, and that *Change
    /// documents* changes it.
    pub(crate) async fn page_facts(
        &self,
        actor: &Actor,
        record: &EntityRef,
    ) -> Result<Option<RecordFacts>, AppError> {
        Ok(self
            .page_of(actor.person.id, record)
            .await?
            .map(|(document, place)| RecordFacts {
                place,
                version: document.version,
                edit: Some(Permission::ChangeDocuments),
            }))
    }

    /// The version of a folder or a document now, told only to a person who sees it; one in the
    /// trash is not there.
    pub(crate) async fn document_version_now(
        &self,
        viewer: UserId,
        record: &EntityRef,
    ) -> Result<Option<i64>, AppError> {
        let failed = |error| internal::<S>(&error);
        let bytes = record.id.to_bytes();
        let found = if record.kind == RecordKind::Document.into() {
            match DocumentId::from_bytes(bytes) {
                Ok(id) => self
                    .store()
                    .document_by_id(id)
                    .await
                    .map_err(failed)?
                    .filter(|document| document.deleted_at.is_none())
                    .map(Entry::Document),
                Err(_) => None,
            }
        } else {
            match FolderId::from_bytes(bytes) {
                Ok(id) => self
                    .store()
                    .folder_by_id(id)
                    .await
                    .map_err(failed)?
                    .filter(|folder| folder.deleted_at.is_none())
                    .map(Entry::Folder),
                Err(_) => None,
            }
        };
        let Some(entry) = found else {
            return Ok(None);
        };
        let sees = self.person_sees(viewer, &entry).await?;
        Ok(sees.then(|| entry.version()))
    }
}

/// What a save of a page writes: the text and the change note, on the version the person started
/// from, under the edit lock taken with `lock_token`, with the members its event adds (*Restore*
/// names the version it restored).
pub(crate) struct PageSave {
    pub(crate) text: String,
    pub(crate) note: Option<String>,
    pub(crate) version: i64,
    pub(crate) lock_token: LockToken,
    pub(crate) also: Vec<FieldChange>,
}

/// What the change of a save of a page writes, once its lock is judged: the page counted up from
/// the version the person started from, its new version with the next number, and the issues its
/// text mentions (*Mentioned in*).
pub(crate) struct PageWrite {
    id: DocumentId,
    person: UserId,
    now: jiff::Timestamp,
    base: i64,
    version: DocumentVersion,
    mentioned: Vec<IssueId>,
}

impl PageWrite {
    /// Writes the page and its version inside the change; stale when the page changed or went
    /// into the trash meanwhile.
    pub(crate) async fn apply<S: AuthStore>(
        self,
        transaction: &mut S::Transaction,
    ) -> Result<Written<Document>, S::Error> {
        let Some(stored) = S::document_by_id_in(transaction, self.id).await? else {
            return Ok(Written::Stale);
        };
        if stored.deleted_at.is_some() {
            return Ok(Written::Stale);
        }
        let after = Document {
            changed_by: self.person,
            changed_at: self.now,
            version: next(stored.version),
            ..stored
        };
        if !S::update_document(transaction, &after, Version::new(self.base)).await? {
            return Ok(Written::Stale);
        }
        let version = DocumentVersion {
            record_version: after.version,
            ..self.version
        };
        S::insert_document_version(transaction, &version).await?;
        S::set_mentioned_issues(transaction, self.id, self.mentioned, self.now).await?;
        Ok(Written::Saved(after))
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// What a new version of the page `document` saved by `actor` takes: the save under the edit
    /// lock, its event and the write of its change. The one way a page gets a version after its
    /// first, for *Save* and for *Restore*; each calls `save_text` with them, so a refused save
    /// keeps the text as the person's draft, as for every long text.
    pub(crate) async fn page_save(
        &self,
        actor: &Actor,
        document: &Document,
        save: PageSave,
    ) -> Result<(TextSave, DomainEvent, PageWrite), AppError> {
        let before = self
            .store()
            .newest_version(document.id)
            .await
            .map_err(|error| internal::<S>(&error))?
            .and_then(|version| version.text);
        let record = entity(RecordKind::Document, document.id);
        let base = self
            .version_for_text(&record, member::TEXT, save.version, document.version)
            .await?;
        let now = self.now();
        let version = DocumentVersion {
            id: DocumentVersionId::generate(&mut self.ids())
                .map_err(|error| AppError::Internal(error.to_string()))?,
            document: document.id,
            record_version: document.version,
            // Given inside the change, after the page was counted up.
            number: FIRST_VERSION,
            author: actor.person.id,
            saved_at: now,
            note: save.note,
            text: Some(save.text.clone()),
            file: None,
            file_name: None,
            preview: PreviewStatus::Without,
        };
        let mentioned = self.mentioned_issues_of(&save.text).await?;
        let mut changes = version_changes(&version, before.as_deref());
        changes.extend(save.also);
        changes.push(counted_up(base));
        let event = self.event(by(actor.person.id), record.clone(), changes)?;
        let text_save = TextSave {
            what: EditWhat {
                record,
                part: TechnicalName::new(PAGE_PART)
                    .map_err(|error| AppError::Internal(error.to_string()))?,
            },
            token: save.lock_token,
            text: save.text,
            version: save.version,
        };
        let write = PageWrite {
            id: document.id,
            person: actor.person.id,
            now,
            base,
            version,
            mentioned,
        };
        Ok((text_save, event, write))
    }
}

/// Saves the text of a page under its edit lock: a new version with its author, time and change
/// note. A refused save keeps the text as the person's draft, as for every long text.
///
/// # Errors
/// `resource.not-found` for a project the person does not see or an address that names no page
/// outside the trash, `access.forbidden` without *See documents* and *Change documents*,
/// `request.invalid` for a text or a note that cannot be one, `edit.lock-lost`, `edit.taken-over`
/// and `edit.version-changed` as for every long text.
pub async fn save_page<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: SavePage,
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
    if document.kind != EntryKind::Page {
        return Err(ErrorCode::NotFound.into());
    }
    let save = PageSave {
        text: page_text(&input.text)?,
        note: note_of(input.note.as_deref())?,
        version: input.version,
        lock_token: input.lock_token,
        also: Vec::new(),
    };
    let (text_save, event, write) = ctx.page_save(&actor, &document, save).await?;
    let saved = ctx
        .save_text(
            actor.person.id,
            Place::Project(project.id),
            &text_save,
            &event,
            move |transaction| Box::pin(write.apply::<S>(transaction)),
        )
        .await?;
    let view = ctx
        .document_view(
            &actor,
            &held,
            &project,
            &restrictions,
            &Entry::Document(saved),
        )
        .await?;
    Ok(held.authorize(view))
}
