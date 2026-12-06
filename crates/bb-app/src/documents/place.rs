//! Where a request about documents lands: the project, what the person holds there, what they see
//! of its documents, and the folder or document an address names. The one rule of sight of
//! documents is `bb-policy`'s (*See documents* in the project and one group of every restriction
//! above, ADR-0051, decisions 6 and 7); here it is asked once for a request through
//! [`Ctx::documents_of`], and a folder or document the person may not see answers like one that
//! does not exist.

use std::collections::BTreeSet;
use std::sync::Arc;

use bb_core::ErrorCode;
use bb_core::document::{Document, DocumentAddress, Folder, FolderTree};
use bb_core::document_restriction::DocumentSight;
use bb_core::event::{EntityRef, RecordKind};
use bb_core::id::{FolderId, ProjectId, UserId};
use bb_core::project::Project;
use bb_policy::{DocumentReader, Evaluation, Permission, Place};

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

/// The documents of a project as a person reaches them: the project, what they hold there, and what
/// they see of its documents.
pub(crate) struct Reached {
    /// The project.
    pub(crate) project: Project,
    /// What the person holds there.
    pub(crate) held: Arc<Evaluation>,
    /// What they see of its documents.
    pub(crate) sight: DocumentSight,
}

impl Entry {
    /// Whether the reader of `sight` sees it.
    pub(crate) fn seen_in(&self, sight: &DocumentSight) -> bool {
        match self {
            Self::Folder(folder) => sight.sees_folder(folder),
            Self::Document(document) => sight.sees_document(document),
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
    /// The documents of the project a person names, when they see them (the one rule of sight of
    /// documents, ADR-0051, decision 7), and also hold `permission` there when one is asked for.
    ///
    /// # Errors
    /// `resource.not-found` for a project the person may not know, `access.forbidden` without *See
    /// documents* or `permission` there.
    pub(crate) async fn documents_of(
        &self,
        actor: &Actor,
        project: &str,
        permission: Option<Permission>,
    ) -> Result<Reached, AppError> {
        let project = self
            .find_project(project)
            .await?
            .map(|found| found.project)
            .ok_or_else(not_found)?;
        let (held, sight) = self.documents_at(actor, project.id, permission).await?;
        Ok(Reached {
            project,
            held,
            sight,
        })
    }

    /// The documents of the project a person names, as [`Self::documents_of`] reaches them with
    /// `permission`, and the folder or document there at `entry` that the person sees: what a
    /// change of one folder or document starts from.
    ///
    /// # Errors
    /// As for [`Self::documents_of`] and [`Self::entry_at`].
    pub(crate) async fn entry_reached(
        &self,
        actor: &Actor,
        (project, entry): (&str, &str),
        permission: Permission,
    ) -> Result<(Reached, Entry), AppError> {
        let reached = self.documents_of(actor, project, Some(permission)).await?;
        let entry = self.entry_at(&reached.sight, entry).await?;
        Ok((reached, entry))
    }

    /// What the person holds in the project of `project`, and what they see of its documents, when
    /// they see them and hold `permission` there when one is asked for: the same rule as
    /// [`Self::documents_of`], for a project known by its ID.
    ///
    /// # Errors
    /// As for [`Self::documents_of`].
    pub(crate) async fn documents_at(
        &self,
        actor: &Actor,
        project: ProjectId,
        permission: Option<Permission>,
    ) -> Result<(Arc<Evaluation>, DocumentSight), AppError> {
        let place = Place::Project(project);
        let mut held = self.require(actor, Permission::SeeDocuments, place).await?;
        if let Some(permission) = permission {
            held = self.require(actor, permission, place).await?;
        }
        let sight = self
            .document_sight(actor.person.id, &held, DocumentReader::Person)
            .await?
            .ok_or_else(not_found)?;
        Ok((held, sight))
    }

    /// What `person`, who holds `held` in a project, sees of its documents, as `reader` reads them:
    /// none without *See documents* there. Three reads: the person's groups, the restrictions of
    /// the project, and where its folders sit when one is restricted.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn document_sight(
        &self,
        person: UserId,
        held: &Evaluation,
        reader: DocumentReader,
    ) -> Result<Option<DocumentSight>, AppError> {
        let Some(project) = held.place().project() else {
            return Ok(None);
        };
        if !held.allows(Permission::SeeDocuments) {
            return Ok(None);
        }
        let failed = |error| internal::<S>(&error);
        let restrictions = self
            .store()
            .restrictions_of(project)
            .await
            .map_err(failed)?;
        let (groups, tree) = if restrictions.is_empty() {
            (BTreeSet::new(), FolderTree::new())
        } else {
            let groups = self
                .store()
                .groups_of(person)
                .await
                .map_err(failed)?
                .into_iter()
                .map(|group| group.id)
                .collect();
            (
                groups,
                self.store().folder_places(project).await.map_err(failed)?,
            )
        };
        Ok(held.document_sight(&groups, &tree, &restrictions, reader))
    }

    /// Whether `person` sees the folder or document `entry`, judged on the person (not on the
    /// actor of the request): what an edit lock, the check of versions and a signed link ask.
    ///
    /// # Errors
    /// An internal error when the engine or the store fails.
    pub(crate) async fn person_sees(
        &self,
        person: UserId,
        entry: &Entry,
    ) -> Result<bool, AppError> {
        let held = self
            .evaluate(person, Place::Project(entry.project()))
            .await?;
        Ok(self
            .document_sight(person, &held, DocumentReader::Person)
            .await?
            .is_some_and(|sight| entry.seen_in(&sight)))
    }

    /// The folder or document of the project of `sight` at `address` that its reader sees, also
    /// one in the trash.
    ///
    /// # Errors
    /// `resource.not-found` when the project has none there that the reader sees.
    pub(crate) async fn entry_at(
        &self,
        sight: &DocumentSight,
        address: &str,
    ) -> Result<Entry, AppError> {
        let entry = self.any_entry_at(sight.project, address).await?;
        if entry.seen_in(sight) {
            Ok(entry)
        } else {
            Err(not_found())
        }
    }

    /// The folder or document of the project at `address`, whoever sees it.
    async fn any_entry_at(&self, project: ProjectId, address: &str) -> Result<Entry, AppError> {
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

    /// The folder of the project of `sight` at `address` that its reader sees and that is not in the
    /// trash: where something is made or moved to. None for no address (the top).
    ///
    /// # Errors
    /// `resource.not-found` when the project has no such folder outside the trash.
    pub(crate) async fn folder_named(
        &self,
        sight: &DocumentSight,
        address: Option<&str>,
    ) -> Result<Option<Folder>, AppError> {
        let Some(address) = address else {
            return Ok(None);
        };
        match self.entry_at(sight, address).await? {
            Entry::Folder(folder) if folder.deleted_at.is_none() => Ok(Some(folder)),
            _ => Err(not_found()),
        }
    }

    /// The document of the project of `sight` at `address` that its reader sees and that is not in
    /// the trash.
    ///
    /// # Errors
    /// `resource.not-found` when the project has no such document outside the trash.
    pub(crate) async fn document_named(
        &self,
        sight: &DocumentSight,
        address: &str,
    ) -> Result<Document, AppError> {
        match self.entry_at(sight, address).await? {
            Entry::Document(document) if document.deleted_at.is_none() => Ok(document),
            _ => Err(not_found()),
        }
    }
}
