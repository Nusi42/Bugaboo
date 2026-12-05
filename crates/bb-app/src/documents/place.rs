//! Where a request about documents lands: the project, what the person holds there, and the folder
//! or document an address names. The one rule of sight of documents is here: a person sees the
//! documents of a project when they hold *See documents* there (ADR-0051, decision 7); every read
//! and change asks it through [`Ctx::documents_of`], and a folder or document they may not see
//! answers like one that does not exist.

use std::sync::Arc;

use bb_core::ErrorCode;
use bb_core::document::{Document, DocumentAddress, Folder};
use bb_core::event::{EntityRef, RecordKind};
use bb_core::id::{FolderId, ProjectId};
use bb_core::project::Project;
use bb_policy::{Evaluation, Permission, Place};

use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, entity, internal};

/// A folder or a document, as an address names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    /// A folder.
    Folder(Folder),
    /// A page or a file.
    Document(Document),
}

impl Entry {
    /// The record of its events and of its edit lock.
    pub(crate) fn record(&self) -> EntityRef {
        match self {
            Self::Folder(folder) => entity(RecordKind::DocumentFolder, folder.id),
            Self::Document(document) => entity(RecordKind::Document, document.id),
        }
    }

    /// The project it belongs to.
    pub(crate) const fn project(&self) -> ProjectId {
        match self {
            Self::Folder(folder) => folder.project,
            Self::Document(document) => document.project,
        }
    }

    /// The folder it sits in; none at the top.
    pub(crate) const fn parent(&self) -> Option<FolderId> {
        match self {
            Self::Folder(folder) => folder.parent,
            Self::Document(document) => document.folder,
        }
    }

    /// What it is called.
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Folder(folder) => &folder.name,
            Self::Document(document) => &document.name,
        }
    }

    /// Its version.
    pub(crate) const fn version(&self) -> i64 {
        match self {
            Self::Folder(folder) => folder.version,
            Self::Document(document) => document.version,
        }
    }

    /// Whether it is in the trash.
    pub(crate) const fn in_trash(&self) -> bool {
        match self {
            Self::Folder(folder) => folder.deleted_at.is_some(),
            Self::Document(document) => document.deleted_at.is_some(),
        }
    }

    /// Whether it went into the trash on its own, not with a folder: only such a one is restored
    /// by itself (ADR-0051, decision 11).
    pub(crate) const fn deleted_on_its_own(&self) -> bool {
        match self {
            Self::Folder(folder) => folder.deleted_at.is_some() && folder.deleted_with.is_none(),
            Self::Document(document) => {
                document.deleted_at.is_some() && document.deleted_with.is_none()
            }
        }
    }
}

/// The answer for an address that names nothing the person may see.
pub(crate) fn not_found() -> AppError {
    AppError::Refused(ErrorCode::NotFound)
}

/// The address a person sent, or `resource.not-found` for text that is none: such an address
/// names nothing.
pub(crate) fn address_of(text: &str) -> Result<DocumentAddress, AppError> {
    text.parse().map_err(|_| not_found())
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The project a person names with what they hold there, when they see its documents (the one
    /// rule of sight of documents, ADR-0051, decision 7), and also hold `permission` when one is
    /// asked for.
    ///
    /// # Errors
    /// `resource.not-found` for a project the person may not know, `access.forbidden` without *See
    /// documents* or `permission` there.
    pub(crate) async fn documents_of(
        &self,
        actor: &Actor,
        project: &str,
        permission: Option<Permission>,
    ) -> Result<(Project, Arc<Evaluation>), AppError> {
        let project = self
            .find_project(project)
            .await?
            .map(|found| found.project)
            .ok_or_else(not_found)?;
        let held = self.documents_at(actor, project.id, permission).await?;
        Ok((project, held))
    }

    /// What the person holds in the project of `project`, when they see its documents and hold
    /// `permission` there when one is asked for: the same rule as [`Self::documents_of`], for a
    /// project known by its ID.
    ///
    /// # Errors
    /// As for [`Self::documents_of`].
    pub(crate) async fn documents_at(
        &self,
        actor: &Actor,
        project: ProjectId,
        permission: Option<Permission>,
    ) -> Result<Arc<Evaluation>, AppError> {
        let place = Place::Project(project);
        let held = self.require(actor, Permission::SeeDocuments, place).await?;
        match permission {
            Some(permission) => self.require(actor, permission, place).await,
            None => Ok(held),
        }
    }

    /// The folder or document of the project at `address`, also one in the trash.
    ///
    /// # Errors
    /// `resource.not-found` when the project has none there.
    pub(crate) async fn entry_at(
        &self,
        project: ProjectId,
        address: &str,
    ) -> Result<Entry, AppError> {
        let address = address_of(address)?;
        let failed = |error| internal::<S>(&error);
        if let Some(folder) = self
            .store()
            .folder_at(project, address.clone())
            .await
            .map_err(failed)?
        {
            return Ok(Entry::Folder(folder));
        }
        self.store()
            .document_at(project, address)
            .await
            .map_err(failed)?
            .map(Entry::Document)
            .ok_or_else(not_found)
    }

    /// The folder of the project at `address` that is not in the trash: where something is made or
    /// moved to. None for no address (the top).
    ///
    /// # Errors
    /// `resource.not-found` when the project has no such folder outside the trash.
    pub(crate) async fn folder_named(
        &self,
        project: ProjectId,
        address: Option<&str>,
    ) -> Result<Option<Folder>, AppError> {
        let Some(address) = address else {
            return Ok(None);
        };
        match self.entry_at(project, address).await? {
            Entry::Folder(folder) if folder.deleted_at.is_none() => Ok(Some(folder)),
            _ => Err(not_found()),
        }
    }

    /// The document of the project at `address` that is not in the trash.
    ///
    /// # Errors
    /// `resource.not-found` when the project has no such document outside the trash.
    pub(crate) async fn document_named(
        &self,
        project: ProjectId,
        address: &str,
    ) -> Result<Document, AppError> {
        match self.entry_at(project, address).await? {
            Entry::Document(document) if document.deleted_at.is_none() => Ok(document),
            _ => Err(not_found()),
        }
    }
}
