//! The trash of a project's documents (DOC-08, ADR-0051, decision 11): the folders and documents
//! that were deleted on their own, newest first, each with who put it there and when. What went in
//! with a folder comes back with it, so it is not listed. Only what the reader sees (the one
//! condition of sight, in the statements); what the trash already gave up (past its period) is not
//! listed, as it cannot be restored any more.

use std::cmp::Reverse;

use bb_core::ErrorCode;
use bb_core::document::EntryKind;
use bb_core::keeping::KeepKind;
use bb_core::paging::window;

use super::place::Reached;
use super::types::{TrashPage, TrashQuery, TrashedView};
use crate::auth::{AppError, AuthStore, Ctx, internal};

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
    let folders = ctx
        .store()
        .seen_trashed_folders(seen.sight.clone(), since)
        .await
        .map_err(failed)?;
    let documents = ctx
        .store()
        .seen_trashed_documents(seen.sight, since)
        .await
        .map_err(failed)?;
    let mut gone: Vec<_> = folders
        .iter()
        .filter_map(|each| {
            Some((
                each.address.clone(),
                EntryKind::Folder,
                each.name.clone(),
                each.deleted_at?,
                each.changed_by,
            ))
        })
        .chain(documents.iter().filter_map(|each| {
            Some((
                each.address.clone(),
                each.kind,
                each.name.clone(),
                each.deleted_at?,
                each.changed_by,
            ))
        }))
        .collect();
    gone.sort_by(|one, other| {
        (Reverse(one.3), one.2.to_lowercase(), &one.0).cmp(&(
            Reverse(other.3),
            other.2.to_lowercase(),
            &other.0,
        ))
    });
    let page = window(gone.len(), input.cursor.as_deref(), input.limit)
        .ok_or(AppError::Refused(ErrorCode::InvalidRequest))?;
    let held = seen.held;
    let shown = &gone[page.start..page.end];
    let mut people: Vec<_> = shown.iter().map(|each| each.4).collect();
    people.sort();
    people.dedup();
    ctx.preload_people(&people).await?;
    let mut items = Vec::with_capacity(shown.len());
    for (id, kind, name, deleted_at, by) in shown {
        items.push(TrashedView {
            id: id.clone(),
            kind: *kind,
            name: name.clone(),
            deleted_at: *deleted_at,
            deleted_by: ctx.changer(&held, *by).await?,
        });
    }
    Ok(held.authorize(TrashPage {
        items,
        next_cursor: page.next,
    }))
}
