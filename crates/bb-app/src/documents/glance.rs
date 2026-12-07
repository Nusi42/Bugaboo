//! Looking at documents by what points to them (a pin, *Recently opened*): a folder or a document is
//! found by its address in its project, or by its record, and shown only to the person who sees it,
//! by the one rule of sight of documents (ADR-0051, decision 7) and never by a rule of the caller's
//! own. A document that is gone, in the trash, of a project the person does not see, or hidden by a
//! restriction answers as one that is not there.

use std::collections::BTreeMap;
use std::collections::btree_map;

use bb_core::document_restriction::DocumentSight;
use bb_core::id::ProjectId;

use super::place::Entry;
use crate::access::Actor;
use crate::auth::{AppError, AuthStore, Ctx};

/// What a person sees of the documents of the projects asked about so far: worked out once for
/// each project, so a list of many documents costs a bounded number of reads.
#[derive(Default)]
pub(crate) struct Sights {
    by_project: BTreeMap<ProjectId, Option<DocumentSight>>,
}

impl<S: AuthStore> Ctx<'_, S> {
    /// Whether `actor` sees `entry` and it is not in the trash, with what they see of its project
    /// worked out once in `sights`.
    ///
    /// # Errors
    /// An internal error when the engine or the store fails.
    pub(crate) async fn sees_entry(
        &self,
        actor: &Actor,
        sights: &mut Sights,
        entry: &Entry,
    ) -> Result<bool, AppError> {
        if entry.in_trash() {
            return Ok(false);
        }
        let project = entry.project();
        let sight = match sights.by_project.entry(project) {
            btree_map::Entry::Occupied(known) => known.into_mut(),
            btree_map::Entry::Vacant(room) => {
                room.insert(self.sight_of_actor(actor, project).await?)
            }
        };
        Ok(sight.as_ref().is_some_and(|sight| entry.seen_in(sight)))
    }

    /// The folder or document at `address` in the project `project` (its short name or ID) when
    /// `actor` sees it and it is not in the trash; none otherwise, whatever the reason.
    ///
    /// # Errors
    /// An internal error when the engine or the store fails.
    pub(crate) async fn entry_seen_at(
        &self,
        actor: &Actor,
        project: &str,
        address: &str,
    ) -> Result<Option<Entry>, AppError> {
        let Some(found) = self.find_project(project).await? else {
            return Ok(None);
        };
        let Some(sight) = self.sight_of_actor(actor, found.project.id).await? else {
            return Ok(None);
        };
        match self.entry_at(&sight, address).await {
            Ok(entry) if !entry.in_trash() => Ok(Some(entry)),
            Ok(_) | Err(AppError::Refused(_)) => Ok(None),
            Err(error) => Err(error),
        }
    }
}
