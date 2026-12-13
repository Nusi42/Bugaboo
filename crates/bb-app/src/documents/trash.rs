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
use bb_core::keeping::{KeepKind, Length, document_keep_years, rule};
use bb_core::paging::{page_len, read_len, window, window_start};
use jiff::Timestamp;

use super::place::Reached;
use super::search::path_of;
use super::store::TreeOf;
use super::types::{TrashPage, TrashQuery, TrashedInside, TrashedView};
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::search::stopped;

/// The most entries one read of the trash takes from each of its two sources, whatever the cursor says.
const READ_BOUND: u64 = 1_000_000;

/// What the trash knows of one entry, before it is shown.
struct Gone {
    /// The folder itself, when it is one: what went in with it is counted by it.
    folder: Option<FolderId>,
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
    let Reached { seen, project } = ctx.documents_of(&actor, &input.project, None).await?;
    let failed = |error| internal::<S>(&error);
    let since = ctx.keep_cutoff(KeepKind::DocumentTrash).await?;
    let sight = seen.sight.clone();
    // Each source is read newest first and only as far as the page and the one after it reach: whatever else the trash holds
    // stays in the database, and the sight condition is the one the statements of the trash always have.
    let start = window_start(input.cursor.as_deref())
        .ok_or(AppError::Refused(ErrorCode::InvalidRequest))?;
    let bound = read_len(start.saturating_add(page_len(Some(input.limit)))).min(READ_BOUND);
    let folders = ctx
        .store()
        .seen_trashed_folders(sight.clone(), since, bound)
        .await
        .map_err(failed)?;
    let documents = ctx
        .store()
        .seen_trashed_documents(sight.clone(), since, bound)
        .await
        .map_err(failed)?;
    let mut gone: Vec<Gone> = folders
        .iter()
        .filter_map(|each| {
            Some(Gone {
                folder: Some(each.id),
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
                folder: None,
                id: each.address.clone(),
                kind: each.kind,
                name: each.name.clone(),
                deleted_at: each.deleted_at?,
                by: each.changed_by,
                parent: each.folder,
            })
        }))
        .collect();
    // The order of the statements, which cut each source: newest first, then by address.
    gone.sort_by(|one, other| {
        (Reverse(one.deleted_at), &one.id).cmp(&(Reverse(other.deleted_at), &other.id))
    });
    // The cursor is a place in the list, as for the list of a folder.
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
    let inside = ctx
        .store()
        .seen_trashed_inside(sight.clone(), folders_of(shown))
        .await
        .map_err(failed)?;
    let mut items = Vec::with_capacity(shown.len());
    for each in shown {
        items.push(TrashedView {
            id: each.id.clone(),
            kind: each.kind,
            name: each.name.clone(),
            from: path_of(each.parent, &by_id),
            deleted_at: each.deleted_at,
            deleted_by: ctx.changer(&held, each.by).await?,
            inside: (each.kind == EntryKind::Folder).then(|| inside_of(each, &inside)),
        });
    }
    let trash = rule(KeepKind::DocumentTrash).length(&ctx.setting_layers_of(None).await?);
    let own = ctx.project_layers(project.id).await?;
    Ok(held.authorize(TrashPage {
        items,
        next_cursor: page.next,
        trash_days: trash.in_days(),
        kept_years: kept_longer_than(trash, document_keep_years(&own)),
    }))
}

/// The years the project keeps its documents, when that is longer than the trash lists them; none otherwise: the one
/// answer of whether the trash has more to say than its own period.
fn kept_longer_than(trash: Length, years: i64) -> Option<i64> {
    let longer = Length::years(years).in_days() > trash.in_days();
    longer.then_some(years)
}

/// The folders among the entries of a page, to count what went into the trash with them.
fn folders_of(shown: &[Gone]) -> Vec<FolderId> {
    shown.iter().filter_map(|each| each.folder).collect()
}

/// The pages and files that went into the trash with the folder `each`, from the counts of the store.
fn inside_of(each: &Gone, counts: &[(FolderId, EntryKind, u64)]) -> TrashedInside {
    let counted = |kind| {
        counts
            .iter()
            .filter(|(folder, found, _)| Some(*folder) == each.folder && *found == kind)
            .map(|(_, _, count)| *count)
            .sum()
    };
    TrashedInside {
        pages: counted(EntryKind::Page),
        files: counted(EntryKind::File),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_08_the_longer_keep_is_told_only_when_it_outlasts_the_trash() {
        let trash = Length::days(30);
        assert_eq!(kept_longer_than(trash, 0), None);
        assert_eq!(kept_longer_than(trash, 6), Some(6));
        assert_eq!(kept_longer_than(Length::days(3650), 6), None);
        assert_eq!(kept_longer_than(Length::days(3650), 11), Some(11));
        // A trash that counts in hours or years is compared by its length, not by its count.
        assert_eq!(kept_longer_than(Length::years(7), 6), None);
        assert_eq!(kept_longer_than(Length::hours(24 * 30), 6), Some(6));
    }
}
