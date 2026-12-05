//! What a place in the tree of a project's documents must keep, judged inside the change after the
//! lock of the project's documents (ADR-0051, decision 1): the folder is there and not in the
//! trash, a name is used once among its siblings (as the names of fields are compared), a folder
//! holds at most `FOLDER_CHILDREN_MAX` folders and documents, and a project at most
//! `DOCUMENTS_PER_PROJECT_MAX` documents outside the trash.

use bb_core::ErrorCode;
use bb_core::document::{DOCUMENTS_PER_PROJECT_MAX, FOLDER_CHILDREN_MAX};
use bb_core::id::{DocumentId, FolderId, ProjectId};
use bb_core::names::same_name;

use super::place::Entry;
use crate::auth::AuthStore;
use crate::projects::Why;

/// The folder or document that goes to a place itself, which its siblings leave out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Own {
    /// A folder.
    Folder(FolderId),
    /// A document.
    Document(DocumentId),
}

impl Own {
    /// The one `entry` is.
    pub(crate) const fn of(entry: &Entry) -> Self {
        match entry {
            Entry::Folder(folder) => Self::Folder(folder.id),
            Entry::Document(document) => Self::Document(document.id),
        }
    }
}

/// A place a folder or a document goes to, with its name there.
#[derive(Clone, Debug)]
pub(crate) struct Spot {
    /// The project.
    pub(crate) project: ProjectId,
    /// The folder; none for the top.
    pub(crate) folder: Option<FolderId>,
    /// The name it has there.
    pub(crate) name: String,
    /// The folder or document itself, when it is there already or comes back.
    pub(crate) own: Option<Own>,
    /// Whether it takes a new place among the children of the folder (made, moved in, restored).
    pub(crate) joins: bool,
}

impl Spot {
    /// Judges the place on what is stored now: the folder is one of the project outside the trash,
    /// no sibling has the name, and a folder that it joins has room.
    ///
    /// # Errors
    /// The store's "aborted" error with `resource.not-found`, `document.name-taken` or
    /// `document.folder-full` said in `stopped`; the error of the store.
    pub(crate) async fn judge<S: AuthStore>(
        &self,
        transaction: &mut S::Transaction,
        stopped: &Why,
    ) -> Result<(), S::Error> {
        if let Some(folder) = self.folder {
            let there = S::folder_by_id_in(transaction, folder).await?;
            if !there
                .is_some_and(|found| found.project == self.project && found.deleted_at.is_none())
            {
                return Err(stopped.stop::<S>(ErrorCode::NotFound));
            }
        }
        let folders = S::child_folders_in(transaction, self.project, self.folder).await?;
        let documents = S::child_documents_in(transaction, self.project, self.folder).await?;
        let siblings: Vec<&str> = folders
            .iter()
            .filter(|folder| self.own != Some(Own::Folder(folder.id)))
            .map(|folder| folder.name.as_str())
            .chain(
                documents
                    .iter()
                    .filter(|document| self.own != Some(Own::Document(document.id)))
                    .map(|document| document.name.as_str()),
            )
            .collect();
        if siblings.iter().any(|name| same_name(name, &self.name)) {
            return Err(stopped.stop::<S>(ErrorCode::DocumentNameTaken));
        }
        if self.joins && siblings.len() >= FOLDER_CHILDREN_MAX {
            return Err(stopped.stop::<S>(ErrorCode::DocumentFolderFull));
        }
        Ok(())
    }

    /// Refuses a place whose folder is in the trash: what is restored comes back after its folder.
    ///
    /// # Errors
    /// The store's "aborted" error with `document.folder-in-trash` said in `stopped`; the error of
    /// the store.
    pub(crate) async fn parent_not_in_trash<S: AuthStore>(
        &self,
        transaction: &mut S::Transaction,
        stopped: &Why,
    ) -> Result<(), S::Error> {
        let Some(folder) = self.folder else {
            return Ok(());
        };
        let in_trash = S::folder_by_id_in(transaction, folder)
            .await?
            .is_some_and(|found| found.deleted_at.is_some());
        if in_trash {
            return Err(stopped.stop::<S>(ErrorCode::DocumentFolderInTrash));
        }
        Ok(())
    }
}

/// Refuses one more document when the project holds as many outside the trash as it may.
///
/// # Errors
/// The store's "aborted" error with `document.too-many` said in `stopped`; the error of the store.
pub(crate) async fn room_for_a_document<S: AuthStore>(
    transaction: &mut S::Transaction,
    project: ProjectId,
    stopped: &Why,
) -> Result<(), S::Error> {
    if S::documents_outside_trash(transaction, project).await? >= DOCUMENTS_PER_PROJECT_MAX as u64 {
        return Err(stopped.stop::<S>(ErrorCode::DocumentsTooMany));
    }
    Ok(())
}
