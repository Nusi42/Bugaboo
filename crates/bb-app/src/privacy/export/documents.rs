//! The folders and documents in the file of *Download my data* (ADR-0044, decision 3; ADR-0051,
//! decisions 7 and 15): the file never shows more than the screens would, so a folder or a document
//! the person made or changed last is in it only while they see it now. One hidden from them by a
//! restriction (or by their rights in its project) gives nothing of its name, its folder or its
//! state; the versions they wrote, with their text and change notes, stay in the file as theirs.

use std::collections::HashMap;

use bb_core::document_restriction::DocumentSight;
use bb_core::event::RecordKind;
use bb_core::id::{DocumentId, FolderId, ProjectId, UserId};

use super::issue_fields::id_in;
use crate::auth::{AppError, AuthStore, Ctx, internal};
use crate::documents::Entry;
use crate::privacy::walk::FoundRow;

/// The field of a row of a folder or a document that holds its ID.
const ID: &str = "id";

/// What the person sees of the documents of each project, judged once for the whole file.
#[derive(Default)]
pub(super) struct SeenDocuments {
    sights: HashMap<ProjectId, Option<DocumentSight>>,
}

impl<S: AuthStore> Ctx<'_, S> {
    /// The folder or document of a row of `kind`, when it is one and is still there.
    async fn entry_of(&self, kind: &str, row: &FoundRow) -> Result<Option<Entry>, AppError> {
        let failed = |error| internal::<S>(&error);
        if kind == RecordKind::Document.code() {
            let Some(id) = id_in::<DocumentId>(row, ID) else {
                return Ok(None);
            };
            return Ok(self
                .store()
                .document_by_id(id)
                .await
                .map_err(failed)?
                .map(Entry::Document));
        }
        if kind == RecordKind::DocumentFolder.code() {
            let Some(id) = id_in::<FolderId>(row, ID) else {
                return Ok(None);
            };
            return Ok(self
                .store()
                .folder_by_id(id)
                .await
                .map_err(failed)?
                .map(Entry::Folder));
        }
        Ok(None)
    }

    /// Whether a row of `kind` stays in the file of `person`: every row that is no folder or
    /// document does; a folder or a document only while the person sees it now.
    pub(super) async fn document_row_seen(
        &self,
        person: UserId,
        (kind, row): (&str, &FoundRow),
        seen: &mut SeenDocuments,
    ) -> Result<bool, AppError> {
        let Some(entry) = self.entry_of(kind, row).await? else {
            return Ok(true);
        };
        let project = entry.project();
        let sight = if let Some(known) = seen.sights.get(&project) {
            known.clone()
        } else {
            let judged = self.sight_of_person(person, project).await?;
            seen.sights.insert(project, judged.clone());
            judged
        };
        Ok(sight.is_some_and(|sight| entry.seen_in(&sight)))
    }
}
