//! *Search documents* (DOC-05, ADR-0016, amendment 2026-12-04, ADR-0051, decision 13): the folders
//! and documents whose names, newest pages or file texts hold every word, in one project or in every
//! project whose documents the reader sees, and Quick search by names. The one rule of sight of
//! documents is turned into a condition of the statement once, here ([`Ctx::document_sight`]), and
//! the store puts it beside the words, so a hit never comes from a document the reader may not see;
//! a page has no total.

use std::collections::HashMap;

use bb_core::ErrorCode;
use bb_core::document::Folder;
use bb_core::document_search::{DocumentSearch, DocumentSight, HitCursor};
use bb_core::id::FolderId;
use bb_core::paging::page_size;
use bb_policy::{Authorized, Permission, Place};
use bb_searchlang::{MAX_TEXT_BYTES, Span, words_mistakes};

use super::types::{DocumentHitPage, DocumentHitView, DocumentSearchQuery, FolderStep};
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::projects::Shown;
use crate::search::stopped;

impl<S: AuthStore> Ctx<'_, S> {
    /// What the reader sees of the documents, as a statement of the store takes it: the projects
    /// where they hold *See documents* (all they see, or the one named), with the view they were
    /// judged from. The one place a read of documents that filters in the database gets its sight.
    ///
    /// # Errors
    /// For a project named: `resource.not-found` when the person may not know it, `access.forbidden`
    /// without *See documents* there.
    pub(crate) async fn document_sight(
        &self,
        actor: &Actor,
        project: Option<&str>,
    ) -> Result<(DocumentSight, Shown), AppError> {
        let shown = self.shown_to(actor).await?;
        let projects = match project {
            Some(project) => vec![self.documents_of(actor, project, None).await?.0.id],
            None => shown
                .holding(Permission::SeeDocuments)
                .into_iter()
                .filter(|project| shown.sees(*project))
                .collect(),
        };
        Ok((
            DocumentSight {
                projects,
                person: actor.person.id,
            },
            shown,
        ))
    }
}

/// The folders above a folder, the top first, from the folders the reader sees: the path ends
/// below the first folder they may not see, as if it were the top.
fn path_of(parent: Option<FolderId>, folders: &HashMap<FolderId, &Folder>) -> Vec<FolderStep> {
    let mut path = Vec::new();
    let mut at = parent;
    // A tree has no loop; the bound keeps a broken one from turning forever.
    while let Some(folder) = at.and_then(|id| folders.get(&id)) {
        if path.len() > folders.len() {
            break;
        }
        path.push(FolderStep {
            id: folder.address.clone(),
            name: folder.name.clone(),
        });
        at = folder.parent;
    }
    path.reverse();
    path
}

/// The folders and documents that hold every word, a page at a time: names that hold the words
/// first, then the newest change, then the ID. Each hit says where the first word was found and
/// shows the words around it.
///
/// # Errors
/// `search.invalid` with the mistakes of the words (too many, one too long, a start too short);
/// `request.invalid` for a text longer than a search may be or a cursor that is none; for a project
/// named, as [`Ctx::document_sight`].
pub async fn search_documents<S: AuthStore>(
    ctx: &Ctx<'_, S>,
    input: DocumentSearchQuery,
) -> Result<Authorized<DocumentHitPage>, AppError> {
    let actor = ctx.actor(&input.session_token).await?;
    if input.words.len() > MAX_TEXT_BYTES {
        return Err(AppError::Refused(ErrorCode::InvalidRequest));
    }
    // The words are judged as the words of a `contains` are, with the same mistakes.
    let mistakes = words_mistakes(&input.words, Span::new(0, input.words.len()));
    if !mistakes.is_empty() {
        return Err(AppError::Mistakes(mistakes));
    }
    let after = input
        .cursor
        .as_deref()
        .map(str::parse::<HitCursor>)
        .transpose()
        .map_err(|_| AppError::Refused(ErrorCode::InvalidRequest))?;
    let (sight, shown) = ctx.document_sight(&actor, input.project.as_deref()).await?;
    let paths_sight = sight.clone();
    let wanted = u64::from(page_size(Some(input.limit)));
    let began = std::time::Instant::now();
    let mut hits = ctx
        .store()
        .search_documents(&DocumentSearch {
            text: input.words.clone(),
            sight,
            only_names: input.only_names,
            after,
            limit: wanted + 1,
            began,
        })
        .await
        .map_err(stopped)?;
    // Folders and documents come apart, each in the order of the search: put together and cut.
    hits.sort_by(|one, other| HitCursor::of(other).key().cmp(&HitCursor::of(one).key()));
    let more = hits.len() as u64 > wanted;
    hits.truncate(usize::try_from(wanted).unwrap_or(usize::MAX));
    let next_cursor = more
        .then(|| hits.last().map(|last| HitCursor::of(last).to_string()))
        .flatten();
    // The pieces are read for the hits the page keeps only.
    let pieces = ctx
        .store()
        .pieces_of(&hits, (&input.words, began))
        .await
        .map_err(stopped)?;
    let parents: Vec<FolderId> = hits.iter().filter_map(|entry| entry.parent).collect();
    let folders = ctx
        .store()
        .folders_above(parents, &paths_sight)
        .await
        .map_err(|error| internal::<S>(&error))?;
    let by_id: HashMap<FolderId, &Folder> =
        folders.iter().map(|folder| (folder.id, folder)).collect();
    let mut items = Vec::with_capacity(hits.len());
    for (entry, piece) in hits.iter().zip(pieces) {
        let Some(project) = shown.reference(entry.project) else {
            continue;
        };
        items.push(DocumentHitView {
            id: entry.address.clone(),
            kind: entry.kind,
            name: entry.name.clone(),
            project,
            path: path_of(entry.parent, &by_id),
            found_in: piece.found_in,
            piece: piece.piece,
            changed_at: entry.changed_at,
        });
    }
    let organization = ctx.evaluation_of(&actor, Place::Organization).await?;
    Ok(organization.authorize(DocumentHitPage { items, next_cursor }))
}

#[cfg(test)]
mod tests {
    use bb_core::document::DocumentAddress;
    use bb_core::id::{ProjectId, SequentialIds, UserId};
    use jiff::Timestamp;

    use super::*;

    fn folder(ids: &mut SequentialIds, parent: Option<FolderId>, name: &str) -> Folder {
        let person = UserId::generate(ids);
        Folder {
            id: FolderId::generate(ids).unwrap(),
            address: DocumentAddress::from_random([u8::try_from(name.len()).unwrap_or(0); 16]),
            project: ProjectId::generate(ids).unwrap(),
            parent,
            name: name.to_owned(),
            made_by: person,
            made_at: Timestamp::UNIX_EPOCH,
            changed_by: person,
            changed_at: Timestamp::UNIX_EPOCH,
            deleted_at: None,
            deleted_with: None,
            version: 1,
        }
    }

    #[test]
    fn doc_05_a_hit_shows_the_folders_above_it_the_top_first() {
        let mut ids = SequentialIds::default();
        let top = folder(&mut ids, None, "Specs");
        let inner = folder(&mut ids, Some(top.id), "Login");
        let folders = [top.clone(), inner.clone()];
        let by_id: HashMap<FolderId, &Folder> =
            folders.iter().map(|each| (each.id, each)).collect();
        let names: Vec<String> = path_of(Some(inner.id), &by_id)
            .into_iter()
            .map(|step| step.name)
            .collect();
        assert_eq!(names, ["Specs", "Login"]);
        assert!(path_of(None, &by_id).is_empty());
        // A folder the reader may not see is not among the folders read: the path ends below it.
        let below = folder(&mut ids, Some(inner.id), "Screens");
        let seen = [inner.clone(), below.clone()];
        let by_id: HashMap<FolderId, &Folder> = seen.iter().map(|each| (each.id, each)).collect();
        let names: Vec<String> = path_of(Some(below.id), &by_id)
            .into_iter()
            .map(|step| step.name)
            .collect();
        assert_eq!(names, ["Login", "Screens"]);
    }
}
