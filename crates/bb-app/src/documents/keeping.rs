//! The keep period of a project's documents (DOC-08, ADR-0045, amendment 2026-12-04; ADR-0051,
//! decision 11): documents are business records, kept until a person deletes them, and a project
//! may keep them longer than the organization, never shorter (`bb_core::keeping::
//! document_keep_years`). Inside the period nothing of the project's documents is deleted for good:
//! the purge of the trash keeps a document whose newest version is inside it, and *Delete this
//! version* refuses a version inside it. This is the one place that turns the period into the
//! moment before which a version is past it.

use bb_core::id::ProjectId;
use bb_core::keeping::{KeepKind, document_keep_years, rule};
use bb_core::settings::Layers;
use bb_core::wording::Region;
use jiff::Timestamp;
use jiff::civil::Date;

use crate::auth::{AppError, AuthStore, Ctx, internal};

/// How many projects one step of the purge of the trash of documents names.
pub const PURGE_PROJECTS: usize = 100;

impl<S: AuthStore> Ctx<'_, S> {
    /// The stored settings of the place of `project`: the organization's and those of the projects
    /// from it up to the top.
    pub(crate) async fn project_layers(&self, project: ProjectId) -> Result<Layers, AppError> {
        self.store()
            .setting_layers(Some(project), None)
            .await
            .map_err(|error| internal::<S>(&error))
    }

    /// The moment before which a version of a document of `project` is past the keep period of the
    /// project's documents now; none while the period is *none*, when nothing is kept past its
    /// deletion.
    ///
    /// # Errors
    /// The error of the store when the settings cannot be read.
    pub(crate) async fn document_keep_cutoff(
        &self,
        project: ProjectId,
    ) -> Result<Option<Timestamp>, AppError> {
        let layers = self.project_layers(project).await?;
        Ok(self.documents_kept_from(&layers)?.map(|(_, start)| start))
    }

    /// The first day still inside the keep period of the documents of the place of `layers` today,
    /// and the moment it starts in the organization's zone: a document or version saved before it
    /// is past the period. None while the period is *none*. The one cutoff of documents, for the
    /// purge of the trash, *Delete this version* and *Delete them*.
    ///
    /// # Errors
    /// An internal error for a period that cannot be counted.
    pub(crate) fn documents_kept_from(
        &self,
        layers: &Layers,
    ) -> Result<Option<(Date, Timestamp)>, AppError> {
        if document_keep_years(layers) == 0 {
            return Ok(None);
        }
        let day = self.kept_from_today_with(rule(KeepKind::Documents), layers)?;
        let start = day
            .to_zoned(Region::of(layers).zone().clone())
            .map_err(|error| AppError::Internal(error.to_string()))?
            .timestamp();
        Ok(Some((day, start)))
    }

    /// Empties the trash of documents of what went into it before `before`, at most `limit`
    /// folders and documents: the projects with such a folder or document, [`PURGE_PROJECTS`] at a
    /// time, each with the cutoff of its keep period, so one statement names a bounded number of
    /// projects however many there are. Says how many went.
    ///
    /// # Errors
    /// The error of the store.
    pub(crate) async fn purge_documents_trash(
        &self,
        before: Timestamp,
        limit: u64,
    ) -> Result<u64, AppError> {
        let failed = |error| internal::<S>(&error);
        let projects = self
            .store()
            .projects_with_trashed_documents(before)
            .await
            .map_err(failed)?;
        let mut gone = 0_u64;
        for some in projects.chunks(PURGE_PROJECTS) {
            let left = limit.saturating_sub(gone);
            if left == 0 {
                break;
            }
            let mut scope = Vec::with_capacity(some.len());
            for project in some {
                scope.push((*project, self.document_keep_cutoff(*project).await?));
            }
            gone = gone.saturating_add(
                self.store()
                    .purge_trashed_documents(before, &scope, left)
                    .await
                    .map_err(failed)?,
            );
        }
        Ok(gone)
    }

    /// Whether a document in the trash is past the period of the trash and kept only by its keep
    /// period: the trash keeps it hidden until the period ends, so it cannot be read or restored
    /// any more (ADR-0051, decision 11).
    ///
    /// # Errors
    /// The error of the store when the settings cannot be read.
    pub(crate) async fn past_the_trash(
        &self,
        deleted_at: Option<Timestamp>,
    ) -> Result<bool, AppError> {
        let Some(deleted_at) = deleted_at else {
            return Ok(false);
        };
        Ok(deleted_at < self.keep_cutoff(KeepKind::DocumentTrash).await?)
    }
}
