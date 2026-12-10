//! Reads of folders by their IDs, together (the pins of folders), for a few dozen at most.

use bb_core::document::Folder;
use bb_core::id::FolderId;
use sea_query::{Expr, ExprTrait as _};

use super::{folder_select, read_folder};
use crate::db::{StoredId as _, Transaction};
use crate::error::StoreError;
use crate::schema::FolderRow;

/// The folders with these IDs that there are, also ones in the trash.
pub(super) async fn folders(
    transaction: &mut Transaction,
    ids: Vec<FolderId>,
) -> Result<Vec<Folder>, StoreError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut select = folder_select();
    select.and_where(Expr::col(FolderRow::Id).is_in(ids.iter().map(|id| id.stored())));
    transaction
        .fetch_all(&select)
        .await?
        .iter()
        .map(read_folder)
        .collect()
}
