//! The folders above the hits of *Search documents* (DOC-05) and above the entries of the trash: one
//! statement for each level up, only the folders the reader sees, within the time of the search.

use bb_app::documents::TreeOf;
use bb_app::search::SearchFailure;
use bb_core::document::Folder;
use bb_core::document_restriction::DocumentSight;
use bb_core::id::FolderId;
use sea_query::{Cond, Expr, ExprTrait as _};

use super::{folder_select, read_folder};
use crate::db::{Database, StoredId as _};
use crate::document_sight::folder_sight_condition;
use crate::schema::FolderRow;

/// The folders above `parents` that the readers of `sights` see, level by level up to the top.
pub(super) async fn folders_above(
    database: &Database,
    parents: Vec<FolderId>,
    tree: TreeOf,
    (sights, began): (&[DocumentSight], std::time::Instant),
) -> Result<Vec<Folder>, SearchFailure> {
    let mut found: Vec<Folder> = Vec::new();
    let mut level = parents;
    level.sort();
    level.dedup();
    while !level.is_empty() {
        let mut select = folder_select();
        select
            .and_where(
                Expr::col((FolderRow::Table, FolderRow::Id))
                    .is_in(level.iter().map(|folder| folder.stored())),
            )
            .cond_where(Cond::all().add(folder_sight_condition(sights)));
        if tree == TreeOf::Live {
            select.and_where(Expr::col((FolderRow::Table, FolderRow::DeletedAt)).is_null());
        }
        let folders = database
            .fetch_all_within(&select, crate::search::time_left(began)?)
            .await
            .map_err(crate::search::stopped)?
            .iter()
            .map(read_folder)
            .collect::<Result<Vec<_>, _>>()
            .map_err(crate::search::failed)?;
        let mut next: Vec<FolderId> = folders
            .iter()
            .filter_map(|folder| folder.parent)
            .filter(|parent| !found.iter().any(|each| each.id == *parent))
            .collect();
        next.sort();
        next.dedup();
        found.extend(folders);
        level = next;
    }
    Ok(found)
}
