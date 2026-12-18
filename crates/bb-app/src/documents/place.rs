//! Where a request about documents lands: the project, what the person holds there, what they see
//! of its documents, and the folder or document an address names. The one rule of sight of
//! documents is `bb-policy`'s (*See documents* in the project and one group of every restriction
//! above, ADR-0051, decisions 6 and 7); here it is asked once for a request through
//! [`Ctx::documents_of`], and a folder or document the person may not see answers like one that
//! does not exist.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use bb_core::ErrorCode;
use bb_core::ai::ToolCaller;
use bb_core::document::{Document, DocumentAddress, Folder, FolderTree};
use bb_core::document_restriction::{DocumentSight, Restriction};
use bb_core::event::{EntityRef, RecordKind};
use bb_core::given::SetTo;
use bb_core::id::{FolderId, GroupId, ProjectId, UserId};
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

    /// Its random address in the project.
    pub(crate) const fn address(&self) -> &DocumentAddress {
        match self {
            Self::Folder(folder) => &folder.address,
            Self::Document(document) => &document.address,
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

    /// When it went into the trash, while it is there.
    pub(crate) const fn deleted_at(&self) -> Option<jiff::Timestamp> {
        match self {
            Self::Folder(folder) => folder.deleted_at,
            Self::Document(document) => document.deleted_at,
        }
    }

    /// Whether it is in the trash.
    pub(crate) const fn in_trash(&self) -> bool {
        self.deleted_at().is_some()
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
    /// What the person holds there, what they see of its documents, and its restrictions.
    pub(crate) seen: Seen,
}

/// What a person reaches of the documents of a project known by its ID: what they hold there,
/// what they see of its documents, and its restrictions.
pub(crate) struct Seen {
    /// What the person holds there.
    pub(crate) held: Arc<Evaluation>,
    /// What they see of its documents.
    pub(crate) sight: DocumentSight,
    /// The restrictions of the project.
    pub(crate) restrictions: Restrictions,
}

/// The restrictions of a project and, when it has one, where all its folders sit (those in the
/// trash too): what the rule of sight and *Restricted* read, once for a request.
#[derive(Clone, Debug, Default)]
pub(crate) struct Restrictions {
    /// The restricted folders and documents.
    pub(crate) list: Vec<Restriction>,
    /// Where every folder sits; empty when nothing is restricted.
    pub(crate) tree: Arc<FolderTree>,
}

/// How a request reads documents: as a person, or as AI with what is kept from AI. The one decision
/// of the reader of documents ([`Ctx::document_reading`]).
pub(crate) struct DocumentReading(Option<crate::ai::Withheld>);

impl DocumentReading {
    /// The reader the one rule of sight judges for.
    pub(crate) const fn reader(&self) -> DocumentReader {
        match self.0 {
            Some(_) => DocumentReader::Ai,
            None => DocumentReader::Person,
        }
    }

    /// Whether the documents of `project` are kept from this reader: every document of a project
    /// kept from AI, for AI (AI-03).
    pub(crate) fn keeps(&self, project: ProjectId) -> bool {
        self.0
            .as_ref()
            .is_some_and(|withheld| withheld.hides_project(project))
    }
}

impl<S: AuthStore> Ctx<'_, S> {
    /// Refuses a change of documents by an agent outside a tool call (ADR-0029, amendment M11):
    /// an agent makes a page only through `create_page`, in its running attempt, and changes,
    /// moves, locks, restricts, uploads or deletes no document on the routes of the API. Every
    /// change of documents asks it, through [`Self::documents_at`], the link of an issue or the lock
    /// of a file.
    ///
    /// # Errors
    /// `access.forbidden` for an agent outside a tool call.
    pub(crate) fn refuse_agent_change(&self, actor: &Actor) -> Result<(), AppError> {
        if actor.agent().is_some() && self.reads_for_ai().is_none() {
            return Err(AppError::Refused(ErrorCode::Forbidden));
        }
        Ok(())
    }

    /// How `actor` reads documents in this request (AI-03, ADR-0051, decision 13): as AI while the
    /// request runs a tool (the assistant acts with the person's own session), and whenever the
    /// actor is an agent or an AI app, also on the routes of the API; then what is kept from AI
    /// is kept from it. A person and their own access key read as the person.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn document_reading(
        &self,
        actor: &Actor,
    ) -> Result<DocumentReading, AppError> {
        if let Some(withheld) = self.reads_for_ai() {
            return Ok(DocumentReading(Some(withheld)));
        }
        let caller = if actor.agent().is_some() {
            ToolCaller::Agent
        } else if actor.app_name().is_some() {
            ToolCaller::AiApp
        } else {
            return Ok(DocumentReading(None));
        };
        let cached = self
            .withheld_of_actor
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .filter(|(kind, _)| *kind == caller);
        if let Some((_, withheld)) = cached {
            return Ok(DocumentReading(Some(withheld)));
        }
        // Read once for the request: a list of documents asks for every project.
        let withheld = self.withheld(caller).await?;
        *self
            .withheld_of_actor
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((caller, withheld.clone()));
        Ok(DocumentReading(Some(withheld)))
    }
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
        let seen = self.documents_at(actor, project.id, permission).await?;
        Ok(Reached { project, seen })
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
        let entry = self.entry_at(&reached.seen.sight, entry).await?;
        Ok((reached, entry))
    }

    /// Whether the person sees the project they name (not only knows of it).
    pub(crate) async fn sees_project_named(
        &self,
        actor: &Actor,
        project: &str,
    ) -> Result<bool, AppError> {
        let Some(found) = self.find_project(project).await? else {
            return Ok(false);
        };
        Ok(self
            .evaluation_of(actor, Place::Project(found.project.id))
            .await?
            .sees_project())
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
    ) -> Result<Seen, AppError> {
        // A project kept from AI is not there for AI, as one that does not exist.
        let reading = self.document_reading(actor).await?;
        if reading.keeps(project) {
            return Err(not_found());
        }
        let place = Place::Project(project);
        let mut held = self.require(actor, Permission::SeeDocuments, place).await?;
        if permission.is_some() {
            self.refuse_agent_change(actor)?;
        }
        if let Some(permission) = permission {
            held = self.require(actor, permission, place).await?;
        }
        let restrictions = self.restrictions_of_project(project).await?;
        let sight = self
            .document_sight(actor.person.id, &held, reading.reader(), &restrictions)
            .await?
            .ok_or_else(not_found)?;
        Ok(Seen {
            held,
            sight,
            restrictions,
        })
    }

    /// The restrictions of the project, with where its folders sit when one is restricted: one
    /// read, two when the project has a restriction ([`Self::restrictions_of_projects`] for one).
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn restrictions_of_project(
        &self,
        project: ProjectId,
    ) -> Result<Restrictions, AppError> {
        Ok(self
            .restrictions_of_projects(&[project])
            .await?
            .remove(&project)
            .unwrap_or_default())
    }

    /// The restrictions of each of the projects, with where the folders of the restricted ones sit:
    /// one read for all of them, two when one has a restriction, however many projects there are.
    /// A project without a restriction has an empty entry.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn restrictions_of_projects(
        &self,
        projects: &[ProjectId],
    ) -> Result<BTreeMap<ProjectId, Restrictions>, AppError> {
        let failed = |error| internal::<S>(&error);
        let list = self
            .store()
            .restrictions_of(projects.to_vec())
            .await
            .map_err(failed)?;
        let mut restricted: Vec<ProjectId> = list.iter().map(|each| each.project).collect();
        restricted.sort();
        restricted.dedup();
        let tree = Arc::new(if restricted.is_empty() {
            FolderTree::new()
        } else {
            self.store()
                .folder_places(restricted.clone())
                .await
                .map_err(failed)?
        });
        Ok(projects
            .iter()
            .map(|project| {
                let own: Vec<Restriction> = list
                    .iter()
                    .filter(|each| each.project == *project)
                    .cloned()
                    .collect();
                // The places of the folders of every restricted project, shared and read once: a
                // folder is in one project, so the others' folders are never asked about.
                let tree = if own.is_empty() {
                    Arc::default()
                } else {
                    Arc::clone(&tree)
                };
                (*project, Restrictions { list: own, tree })
            })
            .collect())
    }

    /// The groups the person, or an agent of the organization, is in: what a restriction lets in.
    /// It is the only thing the groups of an agent are read for (ADR-0029).
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn groups_of_reader(
        &self,
        person: UserId,
    ) -> Result<BTreeSet<GroupId>, AppError> {
        if let Some(agent) = person.agent() {
            return Ok(Box::pin(self.store().agent_places(vec![agent]))
                .await
                .map_err(|error| internal::<S>(&error))?
                .remove(&agent)
                .map(|places| places.groups)
                .unwrap_or_default());
        }
        Ok(self
            .store()
            .groups_of(person)
            .await
            .map_err(|error| internal::<S>(&error))?
            .into_iter()
            .map(|group| group.id)
            .collect())
    }

    /// What `person`, who holds `held` in a project with `restrictions`, sees of its documents, as
    /// `reader` reads them: none where they do not see its documents. The person's groups are read
    /// only when the project has a restriction.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn document_sight(
        &self,
        person: UserId,
        held: &Evaluation,
        reader: DocumentReader,
        restrictions: &Restrictions,
    ) -> Result<Option<DocumentSight>, AppError> {
        if !held.sees_documents() {
            return Ok(None);
        }
        let groups: BTreeSet<GroupId> = if restrictions.list.is_empty() {
            BTreeSet::new()
        } else {
            self.groups_of_reader(person).await?
        };
        Ok(held.document_sight(&groups, &restrictions.tree, &restrictions.list, reader))
    }

    /// Whether `person` sees the folder or document `entry`, judged on the person (not on the
    /// actor of the request): what the version in the answer to a stale change asks.
    ///
    /// # Errors
    /// An internal error when the engine or the store fails.
    pub(crate) async fn person_sees(
        &self,
        person: UserId,
        entry: &Entry,
    ) -> Result<bool, AppError> {
        Ok(self
            .sight_of_person(person, entry.project())
            .await?
            .is_some_and(|sight| entry.seen_in(&sight)))
    }

    /// What `person` sees of the documents of `project` now, judged on the person (not on the
    /// actor of a request); none where they see none.
    ///
    /// # Errors
    /// An internal error when the engine or the store fails.
    pub(crate) async fn sight_of_person(
        &self,
        person: UserId,
        project: ProjectId,
    ) -> Result<Option<DocumentSight>, AppError> {
        let held = self.evaluate(person, Place::Project(project)).await?;
        self.sight_with(person, &held, DocumentReader::Person, project)
            .await
    }

    /// What `person`, who holds `held` in `project`, sees of its documents as `reader` reads them;
    /// none where they see none, and then nothing more is read.
    ///
    /// # Errors
    /// An internal error when the store fails.
    async fn sight_with(
        &self,
        person: UserId,
        held: &Evaluation,
        reader: DocumentReader,
        project: ProjectId,
    ) -> Result<Option<DocumentSight>, AppError> {
        if !held.sees_documents() {
            return Ok(None);
        }
        let restrictions = self.restrictions_of_project(project).await?;
        self.document_sight(person, held, reader, &restrictions)
            .await
    }

    /// The folder or document of the project of `sight` at `address` that its reader sees, also
    /// one in the trash while the trash keeps it for restoring: one kept past the period of the
    /// trash only by the keep period of the project's documents is hidden (ADR-0051, decision 11).
    ///
    /// # Errors
    /// `resource.not-found` when the project has none there that the reader sees.
    pub(crate) async fn entry_at(
        &self,
        sight: &DocumentSight,
        address: &str,
    ) -> Result<Entry, AppError> {
        let entry = self.any_entry_at(sight.project, address).await?;
        if entry.seen_in(sight) && !self.past_the_trash(entry.deleted_at()).await? {
            Ok(entry)
        } else {
            Err(not_found())
        }
    }

    /// Whether `person` sees `document`: the one rule of sight of documents (ADR-0051, decision 7)
    /// for a document known by itself (a link, a notification), judged on the person.
    ///
    /// # Errors
    /// An internal error when the engine or the store fails.
    pub(crate) async fn person_sees_document(
        &self,
        person: UserId,
        document: &Document,
    ) -> Result<bool, AppError> {
        Ok(self
            .sight_of_person(person, document.project)
            .await?
            .is_some_and(|sight| sight.sees_document(document)))
    }

    /// What `actor` sees of the documents of `project`, as a request reads them (an agent or an AI
    /// app as AI); none where they see none.
    ///
    /// # Errors
    /// An internal error when the engine or the store fails.
    pub(crate) async fn sight_of_actor(
        &self,
        actor: &Actor,
        project: ProjectId,
    ) -> Result<Option<DocumentSight>, AppError> {
        let reading = self.document_reading(actor).await?;
        if reading.keeps(project) {
            return Ok(None);
        }
        let held = self.evaluation_of(actor, Place::Project(project)).await?;
        self.sight_with(actor.person.id, &held, reading.reader(), project)
            .await
    }

    /// The document a record of events names, when it is one and `actor` sees it now, as a
    /// request reads it (an agent or an AI app as AI); none for any other record.
    ///
    /// # Errors
    /// An internal error when the engine or the store fails.
    pub(crate) async fn seen_document_of(
        &self,
        actor: &Actor,
        record: &EntityRef,
    ) -> Result<Option<Document>, AppError> {
        let Some(document) = self.document_of_record(record).await? else {
            return Ok(None);
        };
        let seen = self
            .sight_of_actor(actor, document.project)
            .await?
            .is_some_and(|sight| sight.sees_document(&document));
        Ok(seen.then_some(document))
    }

    /// The document a record of events names, also one in the trash, whoever sees it; none for a
    /// record of another kind. The one read of a document by its record: every caller judges sight
    /// itself.
    ///
    /// # Errors
    /// An internal error when the store fails.
    pub(crate) async fn document_of_record(
        &self,
        record: &EntityRef,
    ) -> Result<Option<Document>, AppError> {
        if record.kind != bb_core::event::EntityKind::from(RecordKind::Document) {
            return Ok(None);
        }
        let Ok(id) = bb_core::id::DocumentId::from_bytes(record.id.to_bytes()) else {
            return Ok(None);
        };
        self.store()
            .document_by_id(id)
            .await
            .map_err(|error| internal::<S>(&error))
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

    /// The folder a change of a folder or a document asks for: none asked keeps `current`,
    /// *Nothing* is the top, and an address names a folder the reader of `sight` sees outside the
    /// trash.
    ///
    /// # Errors
    /// As for [`Self::folder_named`].
    pub(crate) async fn folder_after(
        &self,
        sight: &DocumentSight,
        asked: Option<&SetTo<String>>,
        current: Option<FolderId>,
    ) -> Result<Option<FolderId>, AppError> {
        Ok(match asked {
            None => current,
            Some(SetTo::Nothing) => None,
            Some(SetTo::Value(address)) => self
                .folder_named(sight, Some(address))
                .await?
                .map(|folder| folder.id),
        })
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
