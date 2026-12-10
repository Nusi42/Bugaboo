//! Making a folder or a page (DOC-01, ADR-0051, decision 1): planned first, judged as the person
//! (the folder, the name, the ready-made page, the issues the first text names), then written in
//! one change with its event, after the place was judged again inside the change (`spot.rs`). The
//! plan alone is what the preview of `create_page` shows (DOC-09).

use std::sync::Arc;

use bb_core::ErrorCode;
use bb_core::document::links::DocumentFollower;
use bb_core::document::{
    Document, DocumentAddress, DocumentVersion, EntryKind, Folder, clean_document_name,
};
use bb_core::event::FieldChange;
use bb_core::files::PreviewStatus;
use bb_core::id::{DocumentId, DocumentVersionId, FolderId, ProjectId, UserId};
use bb_core::project::Project;
use bb_core::version::FIRST_VERSION;
use bb_policy::{Authorized, Evaluation, Permission};
use jiff::Timestamp;
use serde_json::json;

use super::place::{Entry, Reached, Restrictions, Seen};
use super::spot::{Spot, room_for_a_document};
use super::types::{CreateDocument, DocumentView};
use super::write::{folder_value, kind_of, member, note_of, version_changes};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, by, set_to};
use crate::projects::Why;

/// The new folder or page, with the first version of a page, the issues that version names
/// (*Mentioned in*) and its maker, who follows a page from the start (ISS-07).
#[derive(Clone)]
struct Made {
    entry: Entry,
    version: Option<DocumentVersion>,
    mentioned: Vec<bb_core::id::IssueId>,
    /// The ready-made page it was copied from.
    copied_from: Option<bb_core::id::ReadyMadePageId>,
}

/// Where a new folder or page goes, what it is called, and who makes it when.
struct Origin {
    project: ProjectId,
    folder: Option<FolderId>,
    address: DocumentAddress,
    name: String,
    person: UserId,
    now: Timestamp,
}

impl Made {
    /// The folder, or the page with its first version, that `input` asks for at `origin`; a page
    /// starts with `text`.
    fn of(
        input: &CreateDocument,
        text: Option<&str>,
        origin: Origin,
        ids: &mut impl bb_core::id::IdSource,
    ) -> Result<Self, AppError> {
        let failed = |error: bb_core::id::IdError| AppError::Internal(error.to_string());
        let Origin {
            project,
            folder,
            address,
            name,
            person,
            now,
        } = origin;
        match input.kind {
            EntryKind::Folder => {
                if text.is_some() || input.note.is_some() {
                    return Err(ErrorCode::InvalidRequest.into());
                }
                Ok(Self {
                    entry: Entry::Folder(Folder {
                        id: FolderId::generate(ids).map_err(failed)?,
                        address,
                        project,
                        parent: folder,
                        name,
                        made_by: person,
                        made_at: now,
                        changed_by: person,
                        changed_at: now,
                        deleted_at: None,
                        deleted_with: None,
                        version: FIRST_VERSION,
                    }),
                    version: None,
                    mentioned: Vec::new(),
                    copied_from: None,
                })
            }
            EntryKind::Page => {
                let text = super::page::page_text(text.unwrap_or_default())?;
                let document = Document {
                    id: DocumentId::generate(ids).map_err(failed)?,
                    address,
                    project,
                    folder,
                    kind: EntryKind::Page,
                    name,
                    made_by: person,
                    made_at: now,
                    changed_by: person,
                    changed_at: now,
                    deleted_at: None,
                    deleted_with: None,
                    version: FIRST_VERSION,
                };
                let version = DocumentVersion {
                    id: DocumentVersionId::generate(ids).map_err(failed)?,
                    document: document.id,
                    record_version: FIRST_VERSION,
                    number: FIRST_VERSION,
                    author: person,
                    saved_at: now,
                    note: note_of(input.note.as_deref())?,
                    text: Some(text),
                    file: None,
                    file_name: None,
                    preview: PreviewStatus::Without,
                };
                Ok(Self {
                    entry: Entry::Document(document),
                    version: Some(version),
                    mentioned: Vec::new(),
                    copied_from: None,
                })
            }
            EntryKind::File => Err(ErrorCode::InvalidRequest.into()),
        }
    }

    /// The members of its event: what and where it is, and the first version of a page.
    fn changes(&self) -> Vec<FieldChange> {
        let mut changes = vec![
            set_to(member::PROJECT, json!(self.entry.project().to_string())),
            set_to(member::ADDRESS, json!(made_address(&self.entry))),
            set_to(member::KIND, json!(kind_of(&self.entry).code())),
            set_to(member::NAME, json!(self.entry.name())),
            set_to(member::FOLDER, folder_value(self.entry.parent())),
        ];
        changes.extend(
            self.version
                .iter()
                .flat_map(|first| version_changes(first, None)),
        );
        changes.extend(
            self.copied_from
                .map(|id| set_to(member::READY_MADE, json!(id.to_string()))),
        );
        changes
    }

    /// Writes it inside its change, after its place was judged: a page only while the project has
    /// room for one more document.
    async fn insert<S: AuthStore>(
        &self,
        transaction: &mut S::Transaction,
        project: ProjectId,
        stopped: &Why,
    ) -> Result<(), S::Error> {
        match &self.entry {
            Entry::Folder(folder) => S::insert_folder(transaction, folder).await,
            Entry::Document(document) => {
                room_for_a_document::<S>(transaction, project, stopped).await?;
                S::insert_document(transaction, document).await?;
                let Some(first) = &self.version else {
                    return Ok(());
                };
                S::insert_document_version(transaction, first).await?;
                S::set_mentioned_issues(
                    transaction,
                    document.id,
                    self.mentioned.clone(),
                    document.made_at,
                )
                .await?;
                S::add_document_followers(
                    transaction,
                    &[DocumentFollower {
                        document: document.id,
                        person: document.made_by,
                        since: document.made_at,
                    }],
                )
                .await
            }
        }
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// What [`create_document`] would make of `input` for `actor`, without writing anything: the
    /// preview of a new page (DOC-09, the preview of `create_page`).
    ///
    /// # Errors
    /// As for [`Self::plan_new_entry`].
    pub(crate) async fn preview_create_document(
        &self,
        actor: &Actor,
        input: &CreateDocument,
    ) -> Result<NewEntry, AppError> {
        self.plan_new_entry(actor, input).await
    }

    /// The new folder or page `input` asks `actor` for, judged and planned as [`create_document`]
    /// writes it, without writing anything.
    ///
    /// # Errors
    /// As for [`create_document`], besides those only the change itself finds (a name taken, a
    /// full folder or project).
    async fn plan_new_entry(
        &self,
        actor: &Actor,
        input: &CreateDocument,
    ) -> Result<NewEntry, AppError> {
        let Reached { project, seen } = self
            .documents_of(actor, &input.project, Some(Permission::ChangeDocuments))
            .await?;
        let Seen {
            held,
            sight,
            restrictions,
        } = seen;
        let name = clean_document_name(&input.name).ok_or(ErrorCode::InvalidRequest)?;
        let folder = self.folder_named(&sight, input.folder.as_deref()).await?;
        let address = self.free_address(project.id).await?;
        let origin = Origin {
            project: project.id,
            folder: folder.as_ref().map(|folder| folder.id),
            address,
            name,
            person: actor.person.id,
            now: self.now(),
        };
        let ready_made = match (&input.text, input.ready_made) {
            // A page starts from its own text or from a ready-made page, not from both; only a page
            // starts from one, and only with a session, as the routes of ready-made pages are.
            (Some(_), Some(_)) => return Err(ErrorCode::InvalidRequest.into()),
            (None, Some(_)) if input.kind != EntryKind::Page => {
                return Err(ErrorCode::InvalidRequest.into());
            }
            (None, Some(_)) if actor.key.is_some() => {
                return Err(ErrorCode::AccessKeyNotAllowed.into());
            }
            (None, Some(id)) => Some(self.ready_made_page(id).await?.text),
            _ => None,
        };
        let text = input.text.as_deref().or(ready_made.as_deref());
        let mut made = Made::of(input, text, origin, &mut self.ids())?;
        if ready_made.is_some() {
            made.copied_from = input.ready_made;
        }
        if let Some(first) = made
            .version
            .as_ref()
            .and_then(|first| first.text.as_deref())
        {
            made.mentioned = self.mentioned_issues_of(first).await?;
        }
        Ok(NewEntry {
            project,
            held,
            restrictions,
            folder,
            made,
        })
    }
}

/// A new folder or page as it is planned before it is written: its project, what the person holds
/// there, the folder it goes into and what it is.
pub(crate) struct NewEntry {
    /// The project.
    pub(crate) project: Project,
    held: Arc<Evaluation>,
    restrictions: Restrictions,
    /// The folder it goes into; none at the top.
    pub(crate) folder: Option<Folder>,
    made: Made,
}

impl NewEntry {
    /// The name it will be kept by, cleaned.
    pub(crate) fn name(&self) -> &str {
        self.made.entry.name()
    }

    /// The text of the first version of a page.
    pub(crate) fn text(&self) -> Option<&str> {
        self.made
            .version
            .as_ref()
            .and_then(|first| first.text.as_deref())
    }
}

/// Makes a folder or a page in a folder of a project or at its top. A page may start with a text,
/// which is its first version.
///
/// # Errors
/// `resource.not-found` for a project the person does not see or a folder that is not one of the
/// project (or is in the trash), `access.forbidden` without *See documents* and *Change documents*
/// there, `request.invalid` for a name that cannot be one, a file (it comes by an upload), a text or
/// note for a folder, `document.name-taken`, `document.folder-full`, `document.too-many`.
pub async fn create_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: CreateDocument,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let NewEntry {
        project,
        held,
        restrictions,
        folder,
        made,
    } = ctx.plan_new_entry(&actor, &input).await?;
    let changes = made.changes();
    let event = ctx.event(by(actor.person.id), made.entry.record(), changes)?;
    let spot = Spot {
        project: project.id,
        folder: folder.map(|folder| folder.id),
        name: made.entry.name().to_owned(),
        own: None,
        joins: true,
    };
    let (why, stored) = (Why::default(), made.clone());
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_documents(transaction, spot.project).await?;
                spot.judge::<S>(transaction, &stopped).await?;
                stored
                    .insert::<S>(transaction, spot.project, &stopped)
                    .await
            })
        })
        .await
        .map_err(|error| why.said_or_failed::<S>(&error))?;
    let view = ctx
        .document_view(&actor, &held, &project, &restrictions, &made.entry)
        .await?;
    Ok(held.authorize(view))
}

/// The address of an entry.
fn made_address(entry: &Entry) -> String {
    match entry {
        Entry::Folder(folder) => folder.address.to_string(),
        Entry::Document(document) => document.address.to_string(),
    }
}
