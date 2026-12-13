//! *Lock for editing* of a file (DOC-07, ADR-0051, decision 10; ADR-0019, amendment 2026-12-04): a
//! record of its own, not an edit lock of long text. *Lock for editing* needs *Change documents*; a
//! file has at most one lock. While it holds, only its holder uploads a new version, renames, moves
//! or deletes the file. It ends when its holder uploads a new version (unless *Keep it locked*) or
//! chooses *Unlock*, at *Switch off* and *Remove a person*, and after `FILE_LOCK_DAYS` by a daily
//! job, which tells the holder. A person with *Delete documents* may unlock somebody else's lock:
//! the holder is told and the security log records it.
//!
//! Taking and ending a lock is a change of the file on the version the person looked at, so two
//! people locking at once get one lock and one refusal, and a change that read the file before a
//! lock was taken is refused as stale.

use bb_core::ErrorCode;
use bb_core::document::{Document, EntryKind, FileLock, FileLockNote, folders_inside};
use bb_core::event::{Actor as EventActor, FieldChange};
use bb_core::id::{DocumentId, FolderId, ProjectId, UserId};
use bb_core::keeping::Step;
use bb_core::people_kinds::PeopleKind;
use bb_core::sign_in::SecurityAction;
use bb_core::version::{Version, counted_up};
use bb_policy::{Authorized, Evaluation, PeopleContext, Permission, Place};
use serde_json::json;

use super::place::{Entry, Reached, Seen, not_found};
use super::types::{DocumentView, FileLockChange, FileLockView};
use super::write::member;
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, Done, Stops, by, change_failed, entity, internal};
use crate::keeping::KEEP_STEP_ROWS;
use crate::projects::Why;
use bb_core::event::RecordKind;

/// The member of an event that ends the lock of `holder`: every end of a file lock writes it.
pub(crate) fn lock_end_change(holder: UserId) -> FieldChange {
    FieldChange {
        field: member::FILE_LOCK.to_owned(),
        before: Some(json!(holder.to_string())),
        after: None,
    }
}

/// The members of an event that end the lock of `holder`, with what the holder is told, if
/// anything.
fn lock_ends(holder: UserId, note: Option<FileLockNote>, version: i64) -> Vec<FieldChange> {
    let mut changes = vec![lock_end_change(holder)];
    changes.extend(note.map(|note| told(holder, note)).into_iter().flatten());
    changes.push(counted_up(version));
    changes
}

/// The members that tell `holder` of `note` (ADR-0033: the reader of the outbox tells them).
fn told(holder: UserId, note: FileLockNote) -> Vec<FieldChange> {
    vec![
        crate::auth::set_to(member::FILE_LOCK_NOTE, json!(note.code())),
        crate::auth::set_to(member::TOLD, json!(holder.to_string())),
    ]
}

/// The document as a change of its lock leaves it: the same, one version on. Who changed it last
/// stays the author of its newest version.
async fn count_up<S: AuthStore>(
    transaction: &mut S::Transaction,
    document: &Document,
    stopped: &Why,
) -> Result<(), S::Error> {
    if S::update_document(transaction, document, Version::new(document.version)).await? {
        Ok(())
    } else {
        Err(stopped.stop::<S>(ErrorCode::VersionChanged))
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The lock of `document` when it is a file and one holds; refused with
    /// `document.file-locked` when somebody else than `person` holds it: only the holder uploads,
    /// renames, moves or deletes a locked file.
    ///
    /// # Errors
    /// `document.file-locked`; the error of the store.
    pub(crate) async fn lock_of_holder(
        &self,
        document: &Document,
        person: UserId,
    ) -> Result<Option<FileLock>, AppError> {
        if document.kind != EntryKind::File {
            return Ok(None);
        }
        match self
            .store()
            .file_lock(document.id)
            .await
            .map_err(|error| internal::<S>(&error))?
        {
            Some(lock) if held_by_another(&lock, person) => {
                Err(ErrorCode::DocumentFileLocked.into())
            }
            mine => Ok(mine),
        }
    }

    /// Refuses a change of a file whose lock somebody else than `person` holds; a folder has none.
    ///
    /// # Errors
    /// `document.file-locked`; the error of the store.
    pub(crate) async fn refuse_others_lock(
        &self,
        entry: &Entry,
        person: UserId,
    ) -> Result<(), AppError> {
        if let Entry::Document(document) = entry {
            self.lock_of_holder(document, person).await?;
        }
        Ok(())
    }

    /// Whether a new version of `document` by `person` ends its lock: the holder's new version
    /// does, unless they keep it (*Keep it locked*); refused with `document.file-locked` when
    /// somebody else holds it. The one rule of an upload and of *Restore*.
    ///
    /// # Errors
    /// `document.file-locked`; the error of the store.
    pub(crate) async fn lock_ends_by_new_version(
        &self,
        document: &Document,
        person: UserId,
        keep: bool,
    ) -> Result<bool, AppError> {
        Ok(self.lock_of_holder(document, person).await?.is_some() && !keep)
    }

    /// Writes into the history of each file that its lock ended with a switch-off by `person`, and
    /// counts the file up, as every end of a lock does. A failure is logged: the lock is gone
    /// either way.
    pub(crate) async fn note_file_locks_ended(&self, person: UserId, locks: &[FileLock]) {
        for lock in locks {
            if let Err(error) = self.note_file_lock_ended(person, lock).await {
                tracing::warn!(cause = %error, "the end of a file lock is not in its history");
            }
        }
    }

    /// Writes the end of one lock by a switch-off into the history of its file and counts it up.
    /// A file changed at the same moment is read again and counted up once more.
    async fn note_file_lock_ended(&self, person: UserId, lock: &FileLock) -> Result<(), AppError> {
        let failed = |error| internal::<S>(&error);
        for _ in 0..2 {
            let Some(document) = self
                .store()
                .document_by_id(lock.document)
                .await
                .map_err(failed)?
            else {
                return Ok(());
            };
            let event = self.event(
                by(person),
                entity(RecordKind::Document, document.id),
                lock_ends(lock.holder, None, document.version),
            )?;
            let why = Why::default();
            let stopped = why.clone();
            match self
                .store()
                .record_change(&event, move |transaction| {
                    Box::pin(async move { count_up::<S>(transaction, &document, &stopped).await })
                })
                .await
            {
                Ok(()) => return Ok(()),
                Err(_) if why.said() == Some(ErrorCode::VersionChanged) => {}
                Err(error) => return Err(failed(error)),
            }
        }
        Err(ErrorCode::VersionChanged.into())
    }

    /// The lock of a file as `actor`, who holds `held` in its project, sees it.
    pub(crate) async fn file_lock_view(
        &self,
        actor: &Actor,
        held: &Evaluation,
        document: DocumentId,
    ) -> Result<Option<FileLockView>, AppError> {
        let Some(lock) = self
            .store()
            .file_lock(document)
            .await
            .map_err(|error| internal::<S>(&error))?
        else {
            return Ok(None);
        };
        Ok(Some(self.lock_view_of(actor, held, &lock).await?))
    }

    /// A lock as `actor`, who holds `held` in its project, sees it: the one shape of the lock on the file and in the list.
    pub(crate) async fn lock_view_of(
        &self,
        actor: &Actor,
        held: &Evaluation,
        lock: &FileLock,
    ) -> Result<FileLockView, AppError> {
        let mine = !held_by_another(lock, actor.person.id);
        Ok(FileLockView {
            holder: self
                .person_ref(
                    held,
                    PeopleKind::LastChangedBy,
                    PeopleContext::Ordinary,
                    lock.holder,
                )
                .await?,
            since: lock.since,
            ends_at: lock.ends_at(),
            mine,
            may_unlock: mine || held.allows(Permission::DeleteDocuments),
        })
    }

    /// The file a request about a lock names: a file of the project outside the trash.
    async fn locked_file(
        &self,
        actor: &Actor,
        input: &FileLockChange,
        permission: Option<Permission>,
    ) -> Result<(Reached, Document), AppError> {
        let reached = self.documents_of(actor, &input.project, permission).await?;
        // Every change of a lock, also ending one's own, which asks no permission here.
        self.refuse_agent_change(actor)?;
        let document = self
            .document_named(&reached.seen.sight, &input.document)
            .await?;
        if document.kind != EntryKind::File {
            return Err(ErrorCode::InvalidRequest.into());
        }
        Ok((reached, document))
    }

    /// Ends the locks of files taken more than `FILE_LOCK_DAYS` ago and tells each holder: one
    /// step of the daily job `documents.end-file-locks`. A lock whose file changed meanwhile is
    /// left for the next round.
    ///
    /// # Errors
    /// The error of the store.
    pub(crate) async fn end_old_file_locks(&self) -> Result<Step, AppError> {
        let failed = |error| internal::<S>(&error);
        let now = self.now();
        let locks = self
            .store()
            .file_locks_over(now, KEEP_STEP_ROWS)
            .await
            .map_err(failed)?;
        let mut ended = 0;
        for lock in locks.iter().filter(|lock| lock.is_over(now)) {
            let Some(document) = self
                .store()
                .document_by_id(lock.document)
                .await
                .map_err(failed)?
            else {
                continue;
            };
            let event = self.event(
                EventActor::System,
                entity(RecordKind::Document, document.id),
                lock_ends(lock.holder, Some(FileLockNote::Ended), document.version),
            )?;
            let (why, file) = (Why::default(), document.clone());
            let stopped = why.clone();
            let done = self
                .store()
                .record_change(&event, move |transaction| {
                    Box::pin(async move {
                        if !S::delete_file_lock(transaction, file.id).await? {
                            return Err(stopped.stop::<S>(ErrorCode::NotFound));
                        }
                        count_up::<S>(transaction, &file, &stopped).await
                    })
                })
                .await;
            match done {
                Ok(()) => ended += 1,
                // Changed or unlocked meanwhile: the next round looks again.
                Err(_) if why.said().is_some() => {}
                Err(error) => return Err(failed(error)),
            }
        }
        Ok(Step {
            rows: ended,
            more: Step::of(locks.len() as u64, KEEP_STEP_ROWS).more,
        })
    }
}

/// *Lock for editing*: the person locks a file of the project while they work on it outside
/// Bugaboo, on the version they looked at.
///
/// # Errors
/// `resource.not-found` for a project the person does not see or an address that names no
/// document outside the trash; `access.forbidden` without *See documents* and *Change documents*;
/// `request.invalid` for a page or without a version; `document.file-locked` when somebody holds a
/// lock already (also somebody who took it at the same moment); `edit.version-changed` when the
/// file changed since it was looked at.
pub async fn lock_file<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FileLockChange,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (Reached { project, seen }, document) = ctx
        .locked_file(&actor, &input, Some(Permission::ChangeDocuments))
        .await?;
    let Seen {
        held,
        sight,
        restrictions,
    } = seen;
    let version = input.version.ok_or(ErrorCode::InvalidRequest)?;
    let record = entity(RecordKind::Document, document.id);
    let place = Place::Project(project.id);
    if document.version != version {
        return Err(AppError::stale(record, place, actor.person.id));
    }
    if ctx
        .lock_of_holder(&document, actor.person.id)
        .await?
        .is_some()
    {
        // The person holds it already: nothing changes.
        let view = ctx
            .document_view(
                &actor,
                &held,
                &project,
                &restrictions,
                &Entry::Document(document),
            )
            .await?;
        return Ok(held.authorize(view));
    }
    let lock = FileLock {
        document: document.id,
        holder: actor.person.id,
        since: ctx.now(),
    };
    let event = ctx.event(
        by(actor.person.id),
        record.clone(),
        vec![
            crate::auth::set_to(member::FILE_LOCK, json!(actor.person.id.to_string())),
            counted_up(version),
        ],
    )?;
    let (why, file) = (Why::default(), document.clone());
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                // Under the lock of the project's documents, as a folder that is deleted, moved or
                // renamed judges the locks in it: no lock comes in between.
                S::lock_documents(transaction, file.project).await?;
                count_up::<S>(transaction, &file, &stopped).await?;
                if S::insert_file_lock(transaction, &lock).await? {
                    Ok(())
                } else {
                    Err(stopped.stop::<S>(ErrorCode::DocumentFileLocked))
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
    let after = ctx.document_named(&sight, &input.document).await?;
    let view = ctx
        .document_view(
            &actor,
            &held,
            &project,
            &restrictions,
            &Entry::Document(after),
        )
        .await?;
    Ok(held.authorize(view))
}

/// *Unlock*: ends the lock of a file. Its holder may; somebody else needs *Delete documents*, and
/// then the holder is told and the security log records it.
///
/// # Errors
/// `resource.not-found` for a project the person does not see, an address that names no document
/// outside the trash, or a file without a lock; `access.forbidden` without *See documents*, or
/// without *Delete documents* for somebody else's lock; `request.invalid` for a page;
/// `edit.version-changed` when the file changed at the same moment.
pub async fn unlock_file<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FileLockChange,
) -> Result<Authorized<DocumentView>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (Reached { project, seen }, document) = ctx.locked_file(&actor, &input, None).await?;
    let Seen {
        held,
        sight,
        restrictions,
    } = seen;
    let lock = ctx
        .store()
        .file_lock(document.id)
        .await
        .map_err(|error| internal::<S>(&error))?
        .ok_or_else(not_found)?;
    let somebody_else = held_by_another(&lock, actor.person.id);
    if somebody_else {
        ctx.documents_at(&actor, project.id, Some(Permission::DeleteDocuments))
            .await?;
    }
    let record = entity(RecordKind::Document, document.id);
    let place = Place::Project(project.id);
    let note = somebody_else.then_some(FileLockNote::Unlocked);
    let event = ctx.event(
        by(actor.person.id),
        record.clone(),
        lock_ends(lock.holder, note, document.version),
    )?;
    let (why, file) = (Why::default(), document.clone());
    let stopped = why.clone();
    ctx.store()
        .record_change(&event, move |transaction| {
            Box::pin(async move {
                if !S::delete_file_lock(transaction, file.id).await? {
                    return Err(stopped.stop::<S>(ErrorCode::NotFound));
                }
                count_up::<S>(transaction, &file, &stopped).await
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
    if somebody_else {
        ctx.note(
            SecurityAction::FileUnlockedForSomebodyElse,
            Some(actor.person.id),
            Some(record),
        )
        .await;
    }
    let after = ctx.document_named(&sight, &input.document).await?;
    let view = ctx
        .document_view(
            &actor,
            &held,
            &project,
            &restrictions,
            &Entry::Document(after),
        )
        .await?;
    Ok(held.authorize(view))
}

/// *Ask … to finish*: tells the holder of a file's lock that the person waits for the file, as for
/// a page. Nothing of the file changes.
///
/// # Errors
/// `resource.not-found` for a project the person does not see, an address that names no document
/// outside the trash, or a file without a lock; `access.forbidden` without *See documents* and
/// *Change documents*; `request.invalid` for a page or for the holder themselves.
pub async fn ask_to_finish_file<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: FileLockChange,
) -> Result<Authorized<Done>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let (Reached { seen, .. }, document) = ctx
        .locked_file(&actor, &input, Some(Permission::ChangeDocuments))
        .await?;
    let held = seen.held;
    let lock = ctx
        .store()
        .file_lock(document.id)
        .await
        .map_err(|error| internal::<S>(&error))?
        .ok_or_else(not_found)?;
    if !held_by_another(&lock, actor.person.id) {
        return Err(ErrorCode::InvalidRequest.into());
    }
    let event = ctx.event(
        by(actor.person.id),
        entity(RecordKind::Document, document.id),
        told(lock.holder, FileLockNote::FinishAsked),
    )?;
    ctx.store()
        .record_change(&event, |_| Box::pin(async { Ok(()) }))
        .await
        .map_err(|error| change_failed::<S>(&error, Stops::NONE))?;
    Ok(held.authorize(Done))
}

/// The folders inside `root` of `project`, when no file in `root` or below it is locked by somebody
/// else than `person`: such a file is renamed, moved and deleted by nobody but its holder, also
/// with its folder (ADR-0051, decision 10). Judged after the lock of the project's documents, which
/// taking a file lock holds too, so no lock comes in between.
///
/// # Errors
/// The store's "aborted" error with `document.file-locked` said in `stopped`; the error of the
/// store.
pub(crate) async fn no_others_locks_in<S: AuthStore>(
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

/// For a folder `moved` in `project`, that no file in it or below it is locked by somebody else
/// than `person` ([`no_others_locks_in`]); nothing for a document, whose own lock is judged before.
///
/// # Errors
/// As for [`no_others_locks_in`].
pub(crate) async fn no_others_locks_below<S: AuthStore>(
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

/// Whether the lock of a file is held by somebody else than `person`: the one rule that keeps a person from changing
/// the file, which every change and every answer about what may be done follows.
fn held_by_another(lock: &FileLock, person: UserId) -> bool {
    lock.holder != person
}

/// Whether `person` may make a new version of a file or restore an older one: they may change documents, the file is
/// not in the trash and no lock of somebody else holds it (`lock` is the lock as the person sees it).
pub(crate) fn may_create_a_version(
    may_change: bool,
    in_trash: bool,
    lock: Option<&FileLockView>,
) -> bool {
    may_change && !in_trash && lock.is_none_or(|held| held.mine)
}
