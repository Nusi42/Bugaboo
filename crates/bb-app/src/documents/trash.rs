//! The trash of a project's documents (DOC-08, ADR-0051, decision 11): the folders and documents
//! that were deleted on their own, newest first, each with who put it there and when. What went in
//! with a folder comes back with it, so it is not listed. Only what the reader sees (the one
//! condition of sight, in the statements); what the trash already gave up (past its period) is not
//! listed, as it cannot be restored any more.

use std::cmp::Reverse;
use std::collections::HashMap;

use bb_core::ErrorCode;
use bb_core::document::{DocumentAddress, EntryKind};
use bb_core::id::{FolderId, UserId};
use bb_core::keeping::KeepKind;
use bb_core::paging::window;
use jiff::Timestamp;

use super::place::Reached;
use super::search::path_of;
use super::store::TreeOf;
use super::types::{TrashPage, TrashQuery, TrashedView};
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::search::stopped;

/// What the trash knows of one entry, before it is shown.
struct Gone {
    id: DocumentAddress,
    kind: EntryKind,
    name: String,
    deleted_at: Timestamp,
    by: UserId,
    parent: Option<FolderId>,
}

/// The folders and documents in the trash of a project, newest first, a page at a time.
///
/// # Errors
/// `resource.not-found` for a project the person does not see, `access.forbidden` without *See
/// documents*, `request.invalid` for a cursor that is none.
pub async fn documents_trash<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: TrashQuery,
) -> Result<bb_policy::Authorized<TrashPage>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    let Reached { seen, .. } = ctx.documents_of(&actor, &input.project, None).await?;
    let failed = |error| internal::<S>(&error);
    let since = ctx.keep_cutoff(KeepKind::DocumentTrash).await?;
    let sight = seen.sight.clone();
    let folders = ctx
        .store()
        .seen_trashed_folders(sight.clone(), since)
        .await
        .map_err(failed)?;
    let documents = ctx
        .store()
        .seen_trashed_documents(sight.clone(), since)
        .await
        .map_err(failed)?;
    let mut gone: Vec<Gone> = folders
        .iter()
        .filter_map(|each| {
            Some(Gone {
                id: each.address.clone(),
                kind: EntryKind::Folder,
                name: each.name.clone(),
                deleted_at: each.deleted_at?,
                by: each.changed_by,
                parent: each.parent,
            })
        })
        .chain(documents.iter().filter_map(|each| {
            Some(Gone {
                id: each.address.clone(),
                kind: each.kind,
                name: each.name.clone(),
                deleted_at: each.deleted_at?,
                by: each.changed_by,
                parent: each.folder,
            })
        }))
        .collect();
    gone.sort_by(|one, other| {
        (Reverse(one.deleted_at), one.name.to_lowercase(), &one.id).cmp(&(
            Reverse(other.deleted_at),
            other.name.to_lowercase(),
            &other.id,
        ))
    });
    // The trash of a project is read whole and paged here: it holds at most what the project holds (`DOCUMENTS_PER_PROJECT_MAX`
    // documents and the folders of its tree), the same bound as the list of a folder, so the cursor is a place in the list.
    let page = window(gone.len(), input.cursor.as_deref(), input.limit)
        .ok_or(AppError::Refused(ErrorCode::InvalidRequest))?;
    let held = seen.held;
    let shown = &gone[page.start..page.end];
    let mut people: Vec<_> = shown.iter().map(|each| each.by).collect();
    people.sort();
    people.dedup();
    ctx.preload_people(&people).await?;
    // The folders each entry was in, as far as the reader sees them: the one rule of the paths of a search, over the whole
    // tree, the folders in the trash too, since an entry deleted before its folder stood in that folder. It keeps the time
    // budget of a search, which a page of a few entries never nears.
    let parents: Vec<_> = shown.iter().filter_map(|each| each.parent).collect();
    let above = ctx
        .store()
        .folders_above(
            parents,
            TreeOf::WithTrashed,
            (std::slice::from_ref(&sight), std::time::Instant::now()),
        )
        .await
        .map_err(stopped)?;
    let by_id: HashMap<_, _> = above.iter().map(|folder| (folder.id, folder)).collect();
    let mut items = Vec::with_capacity(shown.len());
    for each in shown {
        items.push(TrashedView {
            id: each.id.clone(),
            kind: each.kind,
            name: each.name.clone(),
            from: path_of(each.parent, &by_id),
            deleted_at: each.deleted_at,
            deleted_by: ctx.changer(&held, each.by).await?,
        });
    }
    Ok(held.authorize(TrashPage {
        items,
        next_cursor: page.next,
    }))
}
