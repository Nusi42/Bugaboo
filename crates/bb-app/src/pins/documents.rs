//! The pins of documents: a page, a file or a folder is shown to the person who sees it by the one
//! rule of sight of documents (`Ctx::sight_of_actor`, ADR-0051, decision 7), never by a rule of its
//! own, so a pin tells nothing of a document the person may not see (ADR-0050, decision 12).

use std::collections::BTreeMap;
use std::collections::btree_map;

use bb_core::document::EntryKind;
use bb_core::id::ProjectId;
use bb_core::pin::{PinKind, PinTarget};
use bb_core::project::Project;

use super::types::PinView;
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::documents::Entry;

impl<S: AuthStore> Ctx<'_, S> {
    /// The views of the pins of documents among `targets`, for the ones the actor sees: a document
    /// that is gone, in the trash, of a project they do not see, or hidden from them by a
    /// restriction has none. The sight of a project is worked out once for all its documents.
    pub(super) async fn viewed_documents(
        &self,
        actor: &Actor,
        targets: &[PinTarget],
        projects: &BTreeMap<ProjectId, &Project>,
    ) -> Result<BTreeMap<PinTarget, PinView>, AppError> {
        let mut views = BTreeMap::new();
        let mut sights = BTreeMap::new();
        for target in targets {
            let entry = match *target {
                PinTarget::Page(id) | PinTarget::File(id) => self
                    .store()
                    .document_by_id(id)
                    .await
                    .map_err(|error| internal::<S>(&error))?
                    .map(Entry::Document),
                PinTarget::Folder(id) => self
                    .store()
                    .folder_by_id(id)
                    .await
                    .map_err(|error| internal::<S>(&error))?
                    .map(Entry::Folder),
                _ => None,
            };
            let Some(entry) = entry else { continue };
            if entry.in_trash() || !is_the_kind(&entry, target.kind()) {
                continue;
            }
            let Some(project) = projects.get(&entry.project()) else {
                continue;
            };
            let sight = match sights.entry(project.id) {
                btree_map::Entry::Occupied(known) => known.into_mut(),
                btree_map::Entry::Vacant(room) => {
                    room.insert(self.sight_of_actor(actor, project.id).await?)
                }
            };
            if sight.as_ref().is_some_and(|sight| entry.seen_in(sight)) {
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

impl<S: AuthStore> Ctx<'_, S> {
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
        let Some(found) = self.find_project(project).await? else {
            return Ok(None);
        };
        let Some(sight) = self.sight_of_actor(actor, found.project.id).await? else {
            return Ok(None);
        };
        let entry = match self.entry_at(&sight, text).await {
            Ok(entry) if !entry.in_trash() && is_the_kind(&entry, kind) => entry,
            Ok(_) | Err(AppError::Refused(_)) => return Ok(None),
            Err(error) => return Err(error),
        };
        Ok(match entry {
            Entry::Folder(folder) => Some(PinTarget::Folder(folder.id)),
            Entry::Document(document) => match kind {
                PinKind::Page => Some(PinTarget::Page(document.id)),
                _ => Some(PinTarget::File(document.id)),
            },
        })
    }
}
