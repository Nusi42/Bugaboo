//! Making folders and pages, renaming and moving them inside their project, deleting them into the
//! trash and taking them out again (DOC-01, DOC-08, ADR-0051, decisions 1 and 11). Each is an event
//! of the folder or document (ARCH-EVENTS) on the version the person looked at (ARCH-VERSIONED).
//!
//! What the tree must keep is judged again inside the change, after the lock of the project's
//! documents (`spot.rs`): a name used once among siblings, the most children of a folder, the most
//! documents of a project, and no folder inside itself. Two people at the same moment cannot both
//! pass.

use bb_core::ErrorCode;
use bb_core::document::links::DocumentFollower;
use bb_core::document::{
    Document, DocumentAddress, DocumentVersion, EntryKind, Folder, clean_change_note,
    clean_document_name, folders_inside, is_inside,
};
use bb_core::event::{EntityKind, FieldChange, RecordKind};
use bb_core::files::PreviewStatus;
use bb_core::given::SetTo;
use bb_core::id::{DocumentId, DocumentVersionId, FolderId, ProjectId, UserId};
use bb_core::sign_in::SecurityAction;
use bb_core::version::{FIRST_VERSION, Version, counted_up, next};
use bb_policy::{Authorized, Permission, Place, move_lifts_a_restriction};
use jiff::Timestamp;
use serde_json::json;

use super::place::{Entry, Reached, Seen, not_found};
use super::spot::{Own, Spot, room_for_a_document};
use super::types::{ChangeDocument, CreateDocument, DeleteDocument, DocumentView};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, by, internal, set_to};
use crate::projects::Why;

/// The names of the members of a folder or a document in its events: defined once, here.
pub(crate) mod member {
    pub(crate) const PROJECT: &str = "project";
    pub(crate) const ADDRESS: &str = "address";
    pub(crate) const KIND: &str = "kind";
    pub(crate) const NAME: &str = "name";
    /// The folder it sits in (for a folder: the folder above it).
    pub(crate) const FOLDER: &str = "folder";
    pub(crate) const DELETED_AT: &str = "deleted-at";
    /// The text of a new version of a page.
    pub(crate) const TEXT: &str = bb_core::document::version_members::TEXT;
    /// The *Change note* of a new version.
    pub(crate) const NOTE: &str = bb_core::document::version_members::NOTE;
    /// The stored file of a new version of a file, by its hash.
    pub(crate) const FILE: &str = bb_core::document::version_members::FILE;
    /// The name a new version of a file was uploaded with.
    pub(crate) const FILE_NAME: &str = bb_core::document::version_members::FILE_NAME;
    /// The groups a folder or a document is restricted to, by their IDs.
    pub(crate) const RESTRICTED_TO: &str = "restricted-to";
    /// Whether a restricted folder is also kept from AI.
    pub(crate) const KEPT_FROM_AI: &str = "kept-from-ai";
    /// The ready-made page a new page was copied from: its mentions are the ready-made page's,
    /// and tell nobody when the page is made.
    pub(crate) const READY_MADE: &str = "ready-made";
    /// What happened to a document, in a notification about it (`DocumentNews`).
    pub(crate) const NEWS: &str = "document-news";
    /// The holder of the lock for editing of a file: set when it is taken, cleared when it ends.
    pub(crate) const FILE_LOCK: &str = bb_core::whose::members::FILE_LOCK;
    /// What the holder of a file lock is told (`FileLockNote`).
    pub(crate) const FILE_LOCK_NOTE: &str = "file-lock-note";
    /// The person an event tells.
    pub(crate) const TOLD: &str = bb_core::whose::members::TOLD;
    /// The number of a version deleted for good (*Delete this version*): never what it held.
    pub(crate) const VERSION_DELETED: &str = "version-deleted";
    /// The number of the version a new version was restored from (*Restore*).
    pub(crate) const RESTORED_FROM: &str = "restored-from";
}

/// How often a new address is drawn when the one drawn is taken in the project.
const ADDRESS_TRIES: usize = 8;

/// The value of a folder in an event: its ID, or nothing for the top.
pub(super) fn folder_value(folder: Option<FolderId>) -> serde_json::Value {
    json!(folder.map(|id| id.to_string()))
}

/// A *Change note* as it is kept, or `request.invalid`.
pub(crate) fn note_of(sent: Option<&str>) -> Result<Option<String>, AppError> {
    clean_change_note(sent).map_err(|_| AppError::Refused(ErrorCode::InvalidRequest))
}

/// The members of the event of a new version: its text or its file, and its note.
pub(crate) fn version_changes(version: &DocumentVersion, before: Option<&str>) -> Vec<FieldChange> {
    let mut changes = Vec::new();
    if let Some(text) = &version.text {
        changes.push(FieldChange {
            field: member::TEXT.to_owned(),
            before: before.map(|text| json!(text)),
            after: Some(json!(text)),
        });
    }
    if let (Some(file), Some(name)) = (version.file, &version.file_name) {
        changes.push(set_to(
            member::FILE,
            json!(bb_core::hex::encode(file.as_bytes())),
        ));
        changes.push(set_to(member::FILE_NAME, json!(name)));
    }
    changes.extend(
        version
            .note
            .as_ref()
            .map(|note| set_to(member::NOTE, json!(note))),
    );
    changes
}

impl<S: AuthStore> Ctx<'_, S> {
    /// A random address that no folder or document of the project has.
    pub(crate) async fn free_address(
        &self,
        project: ProjectId,
    ) -> Result<DocumentAddress, AppError> {
        for _ in 0..ADDRESS_TRIES {
            let address =
                DocumentAddress::from_random(bb_core::id::IdSource::random(&mut self.ids()));
            let taken = self
                .store()
                .address_taken(project, address.clone())
                .await
                .map_err(|error| internal::<S>(&error))?;
            if !taken {
                return Ok(address);
            }
        }
        Err(AppError::Internal(
            "no free address of a document was drawn".to_owned(),
        ))
    }
}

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
    let Reached { project, seen } = ctx
        .documents_of(&actor, &input.project, Some(Permission::ChangeDocuments))
        .await?;
    let Seen {
        held,
        sight,
        restrictions,
    } = seen;
    let name = clean_document_name(&input.name).ok_or(ErrorCode::InvalidRequest)?;
    let folder = ctx
        .folder_named(&sight, input.folder.as_deref())
        .await?
        .map(|folder| folder.id);
    let address = ctx.free_address(project.id).await?;
    let now = ctx.now();
    let origin = Origin {
        project: project.id,
        folder,
        address,
        name,
        person: actor.person.id,
        now,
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
        (None, Some(id)) => Some(ctx.ready_made_page(id).await?.text),
        _ => None,
    };
    let text = input.text.as_deref().or(ready_made.as_deref());
    let mut made = Made::of(&input, text, origin, &mut ctx.ids())?;
    if ready_made.is_some() {
        made.copied_from = input.ready_made;
    }
    if let Some(first) = made
        .version
        .as_ref()
        .and_then(|first| first.text.as_deref())
    {
        made.mentioned = ctx.mentioned_issues_of(first).await?;
    }
    let changes = made.changes();
    let event = ctx.event(by(actor.person.id), made.entry.record(), changes)?;
    let spot = Spot {
        project: project.id,
        folder,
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

/// What an entry is.
pub(crate) const fn kind_of(entry: &Entry) -> EntryKind {
    match entry {
        Entry::Folder(_) => EntryKind::Folder,
        Entry::Document(document) => document.kind,
    }
}

/// The entry as a change leaves it: its name, its folder, whether and when it is in the trash, who
/// changed it, and its next version.
pub(super) fn changed_entry(
    current: &Entry,
    name: String,
    folder: Option<FolderId>,
    deleted_at: Option<Timestamp>,
    actor: &Actor,
    now: Timestamp,
) -> Entry {
    match current {
        Entry::Folder(folder_now) => Entry::Folder(Folder {
            name,
            parent: folder,
            deleted_at,
            changed_by: actor.person.id,
            changed_at: now,
            version: next(folder_now.version),
            ..folder_now.clone()
        }),
        Entry::Document(document) => Entry::Document(Document {
            name,
            folder,
            deleted_at,
            changed_by: actor.person.id,
            changed_at: now,
            version: next(document.version),
            ..document.clone()
        }),
    }
}

/// The folders inside `root` of `project`, when no file in `root` or below it is locked by somebody
/// else than `person`: such a file is renamed, moved and deleted by nobody but its holder, also
/// with its folder (ADR-0051, decision 10). Judged after the lock of the project's documents, which
/// taking a file lock holds too, so no lock comes in between.
///
/// # Errors
/// The store's "aborted" error with `document.file-locked` said in `stopped`; the error of the
/// store.
async fn no_others_locks_in<S: AuthStore>(
    transaction: &mut S::Transaction,
    (project, root): (ProjectId, FolderId),
    person: UserId,
    stopped: &Why,
) -> Result<Vec<FolderId>, S::Error> {
    let tree = S::folder_tree_in(transaction, project).await?;
    let inside = folders_inside(&tree, root);
    let holders: Vec<FolderId> = inside.iter().copied().chain([root]).collect();
    if S::files_locked_by_others(transaction, holders, person).await? > 0 {
        return Err(stopped.stop::<S>(ErrorCode::DocumentFileLocked));
    }
    Ok(inside)
}

/// Writes the entry on the version it had; `false` when it was changed since.
pub(super) async fn update_entry<S: AuthStore>(
    transaction: &mut S::Transaction,
    entry: &Entry,
    version: i64,
) -> Result<bool, S::Error> {
    match entry {
        Entry::Folder(folder) => S::update_folder(transaction, folder, Version::new(version)).await,
        Entry::Document(document) => {
            S::update_document(transaction, document, Version::new(version)).await
        }
    }
}

/// Renames a folder or a document, or moves it to another folder of its project or to the top.
/// Its address stays, so every link keeps working (ADR-0051, decision 2).
///
/// # Errors
/// `resource.not-found` for a project the person does not see, an address that names nothing
/// outside the trash, or a folder to move to that is not there; `access.forbidden` without *See
/// documents* and *Change documents*; `document.restriction-would-lift` for a move out of a
/// restricted folder without *Decide who has which role*; `request.invalid` when nothing is asked or for a name that
/// cannot be one; `document.name-taken`, `document.folder-full`, `document.into-itself`, and
/// `edit.version-changed` when somebody changed it since it was looked at.
pub async fn change_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: ChangeDocument,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (Reached { project, seen }, current) = ctx
        .entry_reached(
            &actor,
            (&input.project, &input.entry),
            Permission::ChangeDocuments,
        )
        .await?;
    let Seen {
        held,
        sight,
        restrictions,
    } = seen;
    if current.in_trash() {
        return Err(not_found());
    }
    // Only the holder of a file's lock renames or moves it (ADR-0051, decision 10).
    if input.name.is_some() || input.folder.is_some() {
        ctx.refuse_others_lock(&current, actor.person.id).await?;
    }
    if input.name.is_none() && input.folder.is_none() && input.fields.is_empty() {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let record = current.record();
    let place = Place::Project(project.id);
    if current.version() != input.version {
        return Err(AppError::stale(record, place, actor.person.id));
    }
    let name = match input.name.as_deref() {
        Some(name) => clean_document_name(name).ok_or(ErrorCode::InvalidRequest)?,
        None => current.name().to_owned(),
    };
    let folder = match &input.folder {
        None => current.parent(),
        Some(SetTo::Nothing) => None,
        Some(SetTo::Value(address)) => ctx
            .folder_named(&sight, Some(address))
            .await?
            .map(|folder| folder.id),
    };
    let (own, changes) = ctx
        .planned_change(&actor, &held, (&current, &input), (&name, folder))
        .await?;
    if changes.len() == 1 {
        let view = ctx
            .document_view(&actor, &held, &project, &restrictions, &current)
            .await?;
        return Ok(held.authorize(view));
    }
    let after = changed_entry(&current, name, folder, None, &actor, ctx.now());
    let event = ctx.event(by(actor.person.id), record.clone(), changes)?;
    let spot = Spot {
        project: project.id,
        folder,
        name: after.name().to_owned(),
        own: Some(Own::of(&current)),
        joins: folder != current.parent(),
    };
    let (why, written, version) = (Why::default(), after.clone(), current.version());
    let (own_writes, item) = (own.writes(), written.record().id);
    let kind = EntityKind::from(RecordKind::Document);
    let (stopped, person) = (why.clone(), actor.person.id);
    let (from, may_lift) = (current.parent(), held.allows(Permission::DecideRoles));
    let lifted = ctx
        .store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_documents(transaction, spot.project).await?;
                for (field, cells) in &own_writes {
                    S::put_field_value(transaction, kind.clone(), item, *field, cells).await?;
                }
                let lifted =
                    judge_move::<S>(transaction, (&spot, &written), (from, may_lift), &stopped)
                        .await?;
                no_others_locks_below::<S>(transaction, (spot.project, &written), person, &stopped)
                    .await?;
                spot.judge::<S>(transaction, &stopped).await?;
                if update_entry::<S>(transaction, &written, version).await? {
                    Ok(lifted)
                } else {
                    Err(stopped.stop::<S>(ErrorCode::VersionChanged))
                }
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::VersionChanged).about(
                &record,
                place,
                actor.person.id,
            )
        })?;
    if lifted {
        ctx.note(
            SecurityAction::DocumentRestrictionLifted,
            Some(actor.person.id),
            Some(record),
        )
        .await;
    }
    let view = ctx
        .document_view(&actor, &held, &project, &restrictions, &after)
        .await?;
    Ok(held.authorize(view))
}

/// For a folder `moved` in `project`, that no file in it or below it is locked by somebody else
/// than `person` ([`no_others_locks_in`]); nothing for a document, whose own lock is judged before.
///
/// # Errors
/// As for [`no_others_locks_in`].
async fn no_others_locks_below<S: AuthStore>(
    transaction: &mut S::Transaction,
    (project, moved): (ProjectId, &Entry),
    person: UserId,
    stopped: &Why,
) -> Result<(), S::Error> {
    if let Entry::Folder(folder) = moved {
        no_others_locks_in::<S>(transaction, (project, folder.id), person, stopped).await?;
    }
    Ok(())
}

/// Judges, inside the change after the lock of the project's documents, a move of `moved` from
/// `from` to the place of `spot`: a folder never goes into itself (ADR-0051, decision 1), and a move
/// out of a restricted folder, which shows it to more people, is refused unless the person may
/// decide who has which role (`may_lift`, decision 6). Says whether the move takes it out of a
/// restricted folder, for the security log.
///
/// # Errors
/// The store's "aborted" error with `document.into-itself` or `document.restriction-would-lift`
/// said in `stopped`; the error of the store.
async fn judge_move<S: AuthStore>(
    transaction: &mut S::Transaction,
    (spot, moved): (&Spot, &Entry),
    (from, may_lift): (Option<FolderId>, bool),
    stopped: &Why,
) -> Result<bool, S::Error> {
    if !spot.joins {
        return Ok(false);
    }
    if let Entry::Folder(folder) = moved {
        let tree = S::folder_tree_in(transaction, spot.project).await?;
        if is_inside(&tree, folder.id, spot.folder) {
            return Err(stopped.stop::<S>(ErrorCode::DocumentIntoItself));
        }
    }
    let restrictions = S::restrictions_of_in(transaction, vec![spot.project]).await?;
    if restrictions.is_empty() {
        return Ok(false);
    }
    let tree = S::folder_places_in(transaction, vec![spot.project]).await?;
    let lifts = move_lifts_a_restriction(&tree, &restrictions, from, spot.folder);
    if lifts && !may_lift {
        return Err(stopped.stop::<S>(ErrorCode::DocumentRestrictionWouldLift));
    }
    Ok(lifts)
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The actor, the documents of the project they reach with *Delete documents*, and the folder
    /// or document `input` names that they see: what a delete and a restore start from.
    async fn entry_to_delete(
        &self,
        input: &DeleteDocument,
    ) -> Result<(Actor, Reached, Entry), AppError> {
        let actor = self.actor(&input.session_token).await?;
        let (reached, entry) = self
            .entry_reached(
                &actor,
                (&input.project, &input.entry),
                Permission::DeleteDocuments,
            )
            .await?;
        Ok((actor, reached, entry))
    }
}

/// Puts a folder with everything in it, or a document, into the trash in one change; *Undo*
/// ([`restore_document`]) takes it out again (ADR-0051, decision 11).
///
/// # Errors
/// `resource.not-found` for a project the person does not see or an address that names nothing
/// outside the trash, `access.forbidden` without *See documents* and *Delete documents*,
/// `edit.version-changed` when it was changed meanwhile.
pub async fn delete_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DeleteDocument,
) -> Result<Authorized<DocumentView>, AppError> {
    let (actor, Reached { project, seen }, current) = ctx.entry_to_delete(&input).await?;
    let Seen {
        held, restrictions, ..
    } = seen;
    if current.in_trash() {
        return Err(not_found());
    }
    ctx.refuse_others_lock(&current, actor.person.id).await?;
    let now = ctx.now();
    let after = changed_entry(
        &current,
        current.name().to_owned(),
        current.parent(),
        Some(now),
        &actor,
        now,
    );
    let record = current.record();
    let place = Place::Project(project.id);
    let event = ctx.event(
        by(actor.person.id),
        record.clone(),
        vec![
            set_to(member::DELETED_AT, json!(now.to_string())),
            counted_up(current.version()),
        ],
    )?;
    let (why, written, version) = (Why::default(), after.clone(), current.version());
    let (stopped, person) = (why.clone(), actor.person.id);
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                let project = written.project();
                S::lock_documents(transaction, project).await?;
                if !update_entry::<S>(transaction, &written, version).await? {
                    return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                }
                if let Entry::Folder(root) = &written {
                    let inside =
                        no_others_locks_in::<S>(transaction, (project, root.id), person, &stopped)
                            .await?;
                    S::trash_with_folder(transaction, root.id, inside, now).await?;
                }
                Ok(())
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::VersionChanged).about(
                &record,
                place,
                actor.person.id,
            )
        })?;
    let view = ctx
        .document_view(&actor, &held, &project, &restrictions, &after)
        .await?;
    Ok(held.authorize(view))
}

/// Takes a folder or a document that was deleted on its own out of the trash (*Undo*): a folder
/// comes back with what was deleted with it, not with what was deleted before it (ADR-0051,
/// decision 11).
///
/// # Errors
/// `resource.not-found` for a project the person does not see or an address that names nothing
/// that was deleted on its own, `access.forbidden` without *See documents* and *Delete documents*,
/// `document.folder-in-trash` while the folder it sits in is in the trash, `document.name-taken`
/// when another took its name meanwhile, `document.folder-full`, `document.too-many`.
pub async fn restore_document<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DeleteDocument,
) -> Result<Authorized<DocumentView>, AppError> {
    let (actor, Reached { project, seen }, current) = ctx.entry_to_delete(&input).await?;
    let Seen {
        held, restrictions, ..
    } = seen;
    if !current.deleted_on_its_own() {
        return Err(not_found());
    }
    let after = changed_entry(
        &current,
        current.name().to_owned(),
        current.parent(),
        None,
        &actor,
        ctx.now(),
    );
    let record = current.record();
    let place = Place::Project(project.id);
    let deleted_at = current.deleted_at();
    let event = ctx.event(
        by(actor.person.id),
        record.clone(),
        vec![
            FieldChange {
                field: member::DELETED_AT.to_owned(),
                before: deleted_at.map(|at| json!(at.to_string())),
                after: None,
            },
            counted_up(current.version()),
        ],
    )?;
    let spot = Spot {
        project: project.id,
        folder: current.parent(),
        name: current.name().to_owned(),
        own: Some(Own::of(&current)),
        joins: true,
    };
    let (why, written, version) = (Why::default(), after.clone(), current.version());
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                S::lock_documents(transaction, spot.project).await?;
                spot.parent_not_in_trash::<S>(transaction, &stopped).await?;
                spot.judge::<S>(transaction, &stopped).await?;
                if !update_entry::<S>(transaction, &written, version).await? {
                    return Err(stopped.stop::<S>(ErrorCode::VersionChanged));
                }
                if let Entry::Folder(root) = &written {
                    S::restore_with_folder(transaction, root.id).await?;
                }
                // Counted after what came back is written: the change goes back when it is more.
                if S::documents_outside_trash(transaction, spot.project).await?
                    > bb_core::document::DOCUMENTS_PER_PROJECT_MAX as u64
                {
                    return Err(stopped.stop::<S>(ErrorCode::DocumentsTooMany));
                }
                Ok(())
            })
        })
        .await
        .map_err(|error| {
            why.answer::<S>(&error, ErrorCode::VersionChanged).about(
                &record,
                place,
                actor.person.id,
            )
        })?;
    let view = ctx
        .document_view(&actor, &held, &project, &restrictions, &after)
        .await?;
    Ok(held.authorize(view))
}
