//! A page is long text of the editing code (DOC-07, ADR-0019, amendment 2026-12-04): a record that
//! `bb-app` owns, with the one part `page`, saved only under its edit lock with its version and lock
//! token, through its route in `LONG_TEXT_ROUTES`. *… is editing*, *Ask … to finish*, *Edit
//! anyway*, drafts and *Compare and save* are the editing code's own; nothing here repeats them.
//! Each save is a new version with its author, time and change note (DOC-02); a draft is none.

use bb_core::ErrorCode;
use bb_core::document::{Document, DocumentVersion, EntryKind, PAGE_PART};
use bb_core::edit::EditWhat;
use bb_core::event::{EntityRef, RecordKind};
use bb_core::files::PreviewStatus;
use bb_core::id::{DocumentId, DocumentVersionId, FolderId, UserId};
use bb_core::technical::TechnicalName;
use bb_core::version::{Version, counted_up, next};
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
    let text = page_text(&input.text)?;
    let note = note_of(input.note.as_deref())?;
    let before = ctx
        .store()
        .newest_version(document.id)
        .await
        .map_err(|error| internal::<S>(&error))?
        .and_then(|version| version.text);
    let record = entity(RecordKind::Document, document.id);
    let base = ctx
        .version_for_text(&record, member::TEXT, input.version, document.version)
        .await?;
    let now = ctx.now();
    let version = DocumentVersion {
        id: DocumentVersionId::generate(&mut ctx.ids())
            .map_err(|error| AppError::Internal(error.to_string()))?,
        document: document.id,
        record_version: document.version,
        author: actor.person.id,
        saved_at: now,
        note,
        text: Some(text.clone()),
        file: None,
        file_name: None,
        preview: PreviewStatus::Without,
    };
    let mentioned = ctx.mentioned_issues_of(&text).await?;
    let mut changes = version_changes(&version, before.as_deref());
    changes.push(counted_up(base));
    let event = ctx.event(by(actor.person.id), record.clone(), changes)?;
    let save = TextSave {
        what: EditWhat {
            record,
            part: TechnicalName::new(PAGE_PART)
                .map_err(|error| AppError::Internal(error.to_string()))?,
        },
        token: input.lock_token,
        text,
        version: input.version,
    };
    let (id, person) = (document.id, actor.person.id);
    let saved = ctx
        .save_text(
            actor.person.id,
            Place::Project(project.id),
            &save,
            &event,
            move |transaction| {
                Box::pin(async move {
                    let Some(stored) = S::document_by_id_in(transaction, id).await? else {
                        return Ok(Written::Stale);
                    };
                    if stored.deleted_at.is_some() {
                        return Ok(Written::Stale);
                    }
                    let after = Document {
                        changed_by: person,
                        changed_at: now,
                        version: next(stored.version),
                        ..stored
                    };
                    if !S::update_document(transaction, &after, Version::new(base)).await? {
                        return Ok(Written::Stale);
                    }
                    let version = DocumentVersion {
                        record_version: after.version,
                        ..version
                    };
                    S::insert_document_version(transaction, &version).await?;
                    S::set_mentioned_issues(transaction, id, mentioned, now).await?;
                    Ok(Written::Saved(after))
                })
            },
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
