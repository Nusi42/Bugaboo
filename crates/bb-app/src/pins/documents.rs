//! The pins of documents: a page, a file or a folder is shown to the person who sees it by the one
//! rule of sight of documents (`documents::Sights`, ADR-0051, decision 7), never by a rule of its
//! own, so a pin tells nothing of a document the person may not see (ADR-0050, decision 12).

use std::collections::BTreeMap;

use bb_core::document::EntryKind;
use bb_core::id::{DocumentId, FolderId, ProjectId};
use bb_core::pin::{PinKind, PinTarget};
use bb_core::project::Project;

use super::types::PinView;
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::documents::{Entry, Sights};

impl<S: AuthStore> Ctx<'_, S> {
    /// The views of the pins of documents among `targets`, for the ones the actor sees: a document
    /// that is gone, in the trash, of a project they do not see, or hidden from them by a
    /// restriction has none.
    pub(super) async fn viewed_documents(
        &self,
        actor: &Actor,
        targets: &[PinTarget],
        projects: &BTreeMap<ProjectId, &Project>,
    ) -> Result<BTreeMap<PinTarget, PinView>, AppError> {
        let mut views = BTreeMap::new();
        let mut sights = Sights::default();
        // The documents and folders of all the pins are read together, two reads however many pins there are.
        let documents: Vec<DocumentId> = targets
            .iter()
            .filter_map(|target| match target {
                PinTarget::Page(id) | PinTarget::File(id) => Some(*id),
                _ => None,
            })
            .collect();
        let folders: Vec<FolderId> = targets
            .iter()
            .filter_map(|target| match target {
                PinTarget::Folder(id) => Some(*id),
                _ => None,
            })
            .collect();
        let failed = |error| internal::<S>(&error);
        let found_documents = self
            .store()
            .documents_by_ids(documents)
            .await
            .map_err(failed)?;
        let found_folders = self.store().folders_by_ids(folders).await.map_err(failed)?;
        for target in targets {
            let entry = match *target {
                PinTarget::Page(id) | PinTarget::File(id) => found_documents
                    .iter()
                    .find(|each| each.id == id)
                    .cloned()
                    .map(Entry::Document),
                PinTarget::Folder(id) => found_folders
                    .iter()
                    .find(|each| each.id == id)
                    .cloned()
                    .map(Entry::Folder),
                _ => None,
            };
            let Some(entry) = entry else { continue };
            let Some(project) = projects.get(&entry.project()) else {
                continue;
            };
            if is_the_kind(&entry, target.kind())
                && self.sees_entry(actor, &mut sights, &entry).await?
            {
                views.insert(
                    *target,
                    PinView {
                        kind: target.kind(),
                        id: target.record(),
                        name: entry.name().to_owned(),
                        short_name: Some(project.short_name.as_str().to_owned()),
                        address: Some(entry.address().to_string()),
                    },
                );
            }
        }
        Ok(views)
    }

    /// The target a request names: a project, saved search or dashboard by its ID, a page, file
    /// or folder by its address in a project. None when the text names none of the kind, and for
    /// a document too when the actor does not see it (the one rule of sight), so a request says
    /// nothing of why.
    pub(super) async fn pin_target_named(
        &self,
        actor: &Actor,
        kind: PinKind,
        text: &str,
        project: Option<&str>,
    ) -> Result<Option<PinTarget>, AppError> {
        if !matches!(kind, PinKind::Page | PinKind::File | PinKind::Folder) {
            return Ok(text.parse().ok().and_then(|id| PinTarget::of(kind, id)));
        }
        let Some(project) = project else {
            return Ok(None);
        };
        let Some(entry) = self.entry_seen_at(actor, project, text).await? else {
            return Ok(None);
        };
        if !is_the_kind(&entry, kind) {
            return Ok(None);
        }
        Ok(match entry {
            Entry::Folder(folder) => Some(PinTarget::Folder(folder.id)),
            Entry::Document(document) if kind == PinKind::Page => {
                Some(PinTarget::Page(document.id))
            }
            Entry::Document(document) => Some(PinTarget::File(document.id)),
        })
    }
}

/// Whether the entry is of the kind the pin says: a pin to a page is not to a file.
fn is_the_kind(entry: &Entry, kind: PinKind) -> bool {
    match (entry, kind) {
        (Entry::Folder(_), PinKind::Folder) => true,
        (Entry::Document(document), PinKind::Page) => document.kind == EntryKind::Page,
        (Entry::Document(document), PinKind::File) => document.kind == EntryKind::File,
        _ => false,
    }
}
