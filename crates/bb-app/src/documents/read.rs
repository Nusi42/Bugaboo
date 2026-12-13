//! Reading the documents of a project (DOC-01, DOC-02): what a folder holds, one folder or document
//! with the text of a page or the file of a file, and the versions of a document. Every read asks
//! the one rule of sight (`place.rs`), and a page costs a fixed number of statements however long
//! the folder or the list of versions is (PERF-N1).

use std::cmp::Ordering;

use bb_core::ErrorCode;
use bb_core::document::{Document, DocumentVersion, EntryKind, Folder};
use bb_core::document_restriction::Restricted;
use bb_core::event::RecordKind;
use bb_core::files::{LinkTarget, PreviewStatus, UNKNOWN_MEDIA_TYPE};
use bb_core::own_fields_value::OwnValues;
use bb_core::paging::{page_size, window};
use bb_core::people_kinds::PeopleKind;
use bb_core::project::Project;
use bb_policy::{Authorized, Evaluation, PeopleContext, Permission, PersonRef};

use super::file_lock::may_create_a_version;
use super::place::{Entry, Restrictions, not_found};
use super::restrict::restricted_here;
use super::types::{
    DocumentQuery, DocumentRights, DocumentVersionsQuery, DocumentView, DocumentsPage,
    DocumentsQuery, EntryView, FileView, VersionPage, VersionView,
};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::projects::ProjectRef;

/// The order of what a folder holds: the folders first, then the documents, each by name.
fn in_order(one: &EntryView, other: &EntryView) -> Ordering {
    (one.kind != EntryKind::Folder)
        .cmp(&(other.kind != EntryKind::Folder))
        .then_with(|| one.name.to_lowercase().cmp(&other.name.to_lowercase()))
        .then_with(|| one.id.cmp(&other.id))
}

impl EntryView {
    /// A folder of the list, restricted or not.
    fn of_folder(folder: &Folder, restrictions: &Restrictions) -> Self {
        Self {
            id: folder.address.clone(),
            kind: EntryKind::Folder,
            name: folder.name.clone(),
            changed_at: folder.changed_at,
            version: folder.version,
            restricted: restricted_here(restrictions, folder.parent, Restricted::Folder(folder.id)),
            lock: None,
        }
    }

    /// A page or a file of the list, restricted or not.
    fn of_document(document: &Document, restrictions: &Restrictions) -> Self {
        Self {
            id: document.address.clone(),
            kind: document.kind,
            name: document.name.clone(),
            changed_at: document.changed_at,
            version: document.version,
            restricted: restricted_here(
                restrictions,
                document.folder,
                Restricted::Document(document.id),
            ),
            lock: None,
        }
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The file of the version as `actor` gets it: its type and size, and the signed links of the
    /// file and of its preview.
    pub(crate) async fn file_view(
        &self,
        actor: &Actor,
        version: &DocumentVersion,
    ) -> Result<Option<FileView>, AppError> {
        let (Some(hash), Some(name)) = (version.file, &version.file_name) else {
            return Ok(None);
        };
        let file = self
            .store()
            .stored_file(hash)
            .await
            .map_err(|error| internal::<S>(&error))?
            .ok_or_else(|| AppError::Internal("a version without its file".to_owned()))?;
        // A file that may not be given shows no preview (ADR-0052, decision 3).
        let check = bb_core::file_check::CheckState::of(self.check_of(hash).await?.as_ref());
        let preview_link = if version.preview == PreviewStatus::Ready && check.is_given() {
            Some(self.link_for(version.id, LinkTarget::Preview, actor.person.id)?)
        } else {
            None
        };
        let plain_text = file.media_type.as_str() == UNKNOWN_MEDIA_TYPE
            && self
                .store()
                .file_text(hash)
                .await
                .map_err(|error| internal::<S>(&error))?
                .is_some_and(|read| read.text.is_some());
        Ok(Some(FileView {
            name: name.clone(),
            media_type: file.media_type.as_str().to_owned(),
            size: u64::try_from(file.size).unwrap_or(0),
            plain_text,
            download_link: self.link_for(version.id, LinkTarget::File, actor.person.id)?,
            preview: version.preview,
            preview_link,
            check,
        }))
    }

    /// One version as the reader, who holds `held`, sees it: its author as *Last changed by*.
    pub(crate) async fn version_view(
        &self,
        held: &Evaluation,
        version: &DocumentVersion,
    ) -> Result<VersionView, AppError> {
        Ok(VersionView {
            id: version.id,
            number: version.number,
            author: self.changer(held, version.author).await?,
            saved_at: version.saved_at,
            note: version.note.clone(),
            file_name: version.file_name.clone(),
            written_by: if version.number == bb_core::version::FIRST_VERSION {
                self.page_written_by(held, version.document).await?
            } else {
                None
            },
        })
    }

    /// How the page `document` was written when AI made it: the mark of the text of its first
    /// version (COMP-09).
    async fn page_written_by(
        &self,
        held: &Evaluation,
        document: bb_core::id::DocumentId,
    ) -> Result<Option<crate::runs::WrittenByView>, AppError> {
        self.written_by(
            held,
            RecordKind::Document,
            document,
            bb_core::document::version_members::TEXT,
        )
        .await
    }

    /// A person as the reader sees the one who changed a document last (PRIV-04, PRIV-12).
    pub(super) async fn changer(
        &self,
        held: &Evaluation,
        person: bb_core::id::UserId,
    ) -> Result<PersonRef, AppError> {
        self.person_ref(
            held,
            PeopleKind::LastChangedBy,
            PeopleContext::Ordinary,
            person,
        )
        .await
    }

    /// The same as [`Self::document_view`], with the restrictions of the project read now: after a
    /// change that may have changed them, or where they were not read for the request.
    pub(crate) async fn fresh_document_view(
        &self,
        actor: &Actor,
        held: &Evaluation,
        project: &Project,
        entry: &Entry,
    ) -> Result<DocumentView, AppError> {
        let restrictions = self.restrictions_of_project(project.id).await?;
        self.document_view(actor, held, project, &restrictions, entry)
            .await
    }

    /// A folder or document as `actor`, who holds `held` in its project, sees it.
    pub(crate) async fn document_view(
        &self,
        actor: &Actor,
        held: &Evaluation,
        project: &Project,
        restrictions: &Restrictions,
        entry: &Entry,
    ) -> Result<DocumentView, AppError> {
        let failed = |error| internal::<S>(&error);
        let folder = match entry.parent() {
            Some(parent) => self
                .store()
                .folder_by_id(parent)
                .await
                .map_err(failed)?
                .map(|found| found.address),
            None => None,
        };
        let (kind, changed_by, changed_at, newest) = match entry {
            Entry::Folder(found) => (EntryKind::Folder, found.changed_by, found.changed_at, None),
            Entry::Document(document) => (
                document.kind,
                document.changed_by,
                document.changed_at,
                self.store()
                    .newest_version(document.id)
                    .await
                    .map_err(failed)?,
            ),
        };
        let page = match newest.as_ref().and_then(|version| version.text.as_ref()) {
            Some(text) => Some(self.page_view(actor, text).await?),
            None => None,
        };
        let written_by = match entry {
            Entry::Document(document) => self.page_written_by(held, document.id).await?,
            Entry::Folder(_) => None,
        };
        let (following, own_fields) = match entry {
            Entry::Folder(_) => (None, OwnValues::default()),
            Entry::Document(document) => {
                let following = Some(
                    self.store()
                        .document_followers(document.id)
                        .await
                        .map_err(failed)?
                        .iter()
                        .any(|follower| follower.person == actor.person.id),
                );
                let item = document.id.into();
                let values = self.load_values(RecordKind::Document, &[item]).await?;
                (following, values.shown(held, None, item))
            }
        };
        let file = match &newest {
            Some(version) => self.file_view(actor, version).await?,
            None => None,
        };
        let (address, name, version) = match entry {
            Entry::Folder(found) => (found.address.clone(), found.name.clone(), found.version),
            Entry::Document(document) => (
                document.address.clone(),
                document.name.clone(),
                document.version,
            ),
        };
        let lock = match entry {
            Entry::Document(document) => self.file_lock_view(actor, held, document.id).await?,
            Entry::Folder(_) => None,
        };
        let may_change = held.allows(Permission::ChangeDocuments);
        let may_restrict = held.allows(Permission::DecideRoles);
        let restriction = self
            .restriction_of(restrictions, entry, may_restrict)
            .await?;
        Ok(DocumentView {
            id: address,
            record: entry.record(),
            kind,
            name,
            project: ProjectRef::from(project),
            folder,
            changed_by: self.changer(held, changed_by).await?,
            changed_at,
            note: newest.and_then(|version| version.note),
            page,
            file,
            in_trash: entry.in_trash(),
            may: DocumentRights {
                change: may_change,
                delete: held.allows(Permission::DeleteDocuments),
                manage_versions: held.allows(Permission::ManageVersions),
            },
            may_new_version: may_create_a_version(may_change, entry.in_trash(), lock.as_ref()),
            lock,
            restriction,
            following,
            own_fields,
            written_by,
            version,
        })
    }
}

/// One version of a document as it is read for its text (DOC-09): the document, the version, the
/// file of a file and the text, the Markdown of a page or the text read from a file that may be
/// given. Read through the one rule of sight, like every read of documents.
pub(crate) struct DocumentText {
    /// The project of the document.
    pub(crate) project: Project,
    /// The document.
    pub(crate) document: Document,
    /// The version read.
    pub(crate) version: DocumentVersion,
    /// The stored file of a file.
    pub(crate) file: Option<bb_core::files::StoredFile>,
    /// The text: a page's Markdown, or the text read from a file; none for a file whose text was
    /// not read, has none or may not be given.
    pub(crate) text: Option<String>,
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The newest version of the document at `address` of the project `project` that `actor`
    /// sees, or the one with `number`, with its text.
    ///
    /// # Errors
    /// `resource.not-found` for a project the person does not see, a document they do not see or
    /// that is in the trash, or a number the document has no version with; `access.forbidden`
    /// without *See documents*.
    pub(crate) async fn document_read(
        &self,
        actor: &Actor,
        (project, address): (&str, &str),
        number: Option<i64>,
    ) -> Result<DocumentText, AppError> {
        let reached = self.documents_of(actor, project, None).await?;
        let document = self.document_named(&reached.seen.sight, address).await?;
        let failed = |error| internal::<S>(&error);
        let version = match number {
            Some(number) => self.numbered(&document, number).await?,
            None => self
                .store()
                .newest_version(document.id)
                .await
                .map_err(failed)?
                .ok_or_else(not_found)?,
        };
        let (file, text) = match version.file {
            None => (None, version.text.clone()),
            Some(hash) => {
                let file = self.store().stored_file(hash).await.map_err(failed)?;
                // Only the text of a file that may be given (ADR-0052, decision 3).
                let given =
                    bb_core::file_check::CheckState::of(self.check_of(hash).await?.as_ref())
                        .is_given();
                let text = if given {
                    self.store()
                        .file_text(hash)
                        .await
                        .map_err(failed)?
                        .and_then(|read| read.text)
                } else {
                    None
                };
                (file, text)
            }
        };
        Ok(DocumentText {
            project: reached.project,
            document,
            version,
            file,
            text,
        })
    }
}

/// What a folder of a project holds, or the top of its documents: the folders first, then the
/// pages and files, each by name, a page at a time. Only what the reader sees (the one condition of
/// sight, in the statements), nothing in the trash, and no count of anything.
///
/// # Errors
/// `resource.not-found` for a project the person does not see or a folder that is not one of the
/// project (or is in the trash), `access.forbidden` without *See documents*, `request.invalid` for a
/// cursor that is none.
pub async fn documents<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DocumentsQuery,
) -> Result<Authorized<DocumentsPage>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let reached = ctx.documents_of(&actor, &input.project, None).await?;
    let folder = ctx
        .folder_named(&reached.seen.sight, input.folder.as_deref())
        .await?
        .map(|found| found.id);
    let failed = |error| internal::<S>(&error);
    let folders = ctx
        .store()
        .seen_child_folders(folder, reached.seen.sight.clone())
        .await
        .map_err(failed)?;
    let documents = ctx
        .store()
        .seen_child_documents(folder, reached.seen.sight)
        .await
        .map_err(failed)?;
    let held = reached.seen.held;
    let restrictions = reached.seen.restrictions;
    let mut items: Vec<EntryView> = folders
        .iter()
        .map(|folder| EntryView::of_folder(folder, &restrictions))
        .chain(
            documents
                .iter()
                .map(|document| EntryView::of_document(document, &restrictions)),
        )
        .collect();
    items.sort_by(in_order);
    let page = window(items.len(), input.cursor.as_deref(), input.limit)
        .ok_or(AppError::Refused(ErrorCode::InvalidRequest))?;
    let next_cursor = page.next.clone();
    let mut shown: Vec<EntryView> = items.drain(page.start..page.end).collect();
    // The locks of the files on this page, in one read (PERF-N1), each as the reader sees it.
    let files: Vec<_> = documents
        .iter()
        .filter(|document| shown.iter().any(|entry| entry.id == document.address))
        .map(|document| document.id)
        .collect();
    let locks = ctx
        .store()
        .file_locks_of(files)
        .await
        .map_err(|error| internal::<S>(&error))?;
    let holders: Vec<_> = locks.iter().map(|lock| lock.holder).collect();
    ctx.preload_people(&holders).await?;
    for lock in locks {
        let Some(document) = documents
            .iter()
            .find(|document| document.id == lock.document)
        else {
            continue;
        };
        if let Some(entry) = shown.iter_mut().find(|entry| entry.id == document.address) {
            entry.lock = Some(ctx.lock_view_of(&actor, &held, &lock).await?);
        }
    }
    Ok(held.authorize(DocumentsPage {
        items: shown,
        next_cursor,
    }))
}

/// One folder or document of a project, also one in the trash: a page with its text and its HTML,
/// a file with the signed links of its file and preview.
///
/// # Errors
/// `resource.not-found` for a project the person does not see or an address that names nothing,
/// `access.forbidden` without *See documents*.
pub async fn document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DocumentQuery,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let reached = ctx.documents_of(&actor, &input.project, None).await?;
    let entry = ctx.entry_at(&reached.seen.sight, &input.entry).await?;
    let view = ctx
        .document_view(
            &actor,
            &reached.seen.held,
            &reached.project,
            &reached.seen.restrictions,
            &entry,
        )
        .await?;
    Ok(reached.seen.held.authorize(view))
}

/// The versions of a document, newest first, a page at a time: each with its author (as *Last
/// changed by*), its time and its change note.
///
/// # Errors
/// `resource.not-found` for a project the person does not see or an address that names no
/// document, `access.forbidden` without *See documents*, `request.invalid` for a cursor that is
/// none.
pub async fn document_versions<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DocumentVersionsQuery,
) -> Result<Authorized<VersionPage>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let reached = ctx.documents_of(&actor, &input.project, None).await?;
    let held = reached.seen.held;
    let Entry::Document(document) = ctx.entry_at(&reached.seen.sight, &input.document).await?
    else {
        return Err(not_found());
    };
    let before = input
        .cursor
        .as_deref()
        .map(str::parse::<i64>)
        .transpose()
        .map_err(|_| AppError::Refused(ErrorCode::InvalidRequest))?;
    let wanted = u64::from(page_size(Some(input.limit)));
    let mut versions = ctx
        .store()
        .versions_of(document.id, before, wanted + 1)
        .await
        .map_err(|error| internal::<S>(&error))?;
    let more = versions.len() as u64 > wanted;
    versions.truncate(usize::try_from(wanted).unwrap_or(usize::MAX));
    let next_cursor = more
        .then(|| versions.last().map(|last| last.record_version.to_string()))
        .flatten();
    let mut authors: Vec<_> = versions.iter().map(|version| version.author).collect();
    authors.sort();
    authors.dedup();
    ctx.preload_people(&authors).await?;
    let mut items = Vec::with_capacity(versions.len());
    for version in &versions {
        items.push(ctx.version_view(&held, version).await?);
    }
    Ok(held.authorize(VersionPage { items, next_cursor }))
}
