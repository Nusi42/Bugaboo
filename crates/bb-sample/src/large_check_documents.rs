//! The check of the documents of the large dataset (architecture §11, *Large dataset*): what the
//! database holds against what [`crate::large_documents`] made, and against the limits of a project
//! and a folder; the counts go into the fingerprint.
//!
//! - **Counts:** as many folders, pages and files as were made, none in the trash.
//! - **Limits:** no project holds more documents than `DOCUMENTS_PER_PROJECT_MAX`, no folder more
//!   entries than `FOLDER_CHILDREN_MAX`; the biggest project and its first folder hold what was
//!   planned (both full at the full scale).
//! - **Links:** the first issue of the biggest project has the pages that name it, the page of
//!   chips is linked to every issue it names, and the other page has all its versions.
//! - **Search:** the text of the files is read and in the index: a word that stands only in the
//!   lines of pages and files finds a file of the biggest project.

use std::collections::BTreeSet;
use std::hash::Hash as _;

use bb_app::documents::{DocumentLinkStore as _, DocumentStore};
use bb_app::ports::ChangeStore as _;
use bb_app::projects::ProjectStore as _;
use bb_core::document::links::LinkKind;
use bb_core::document::{DOCUMENTS_PER_PROJECT_MAX, EntryKind, FOLDER_CHILDREN_MAX};
use bb_core::document_restriction::DocumentSight;
use bb_core::document_search::DocumentSearch;

use bb_core::document::Document;
use bb_core::id::{FolderId, ProjectId};
use bb_store::AuthStorage;

use crate::error::SampleError;
use crate::generate::Sample;
use crate::large_documents::{FILE_ONLY_WORD, Made};

/// The most documents of one issue and versions of one page the check reads.
const READ_AT_MOST: u64 = 100_000;
/// How many hits of the search the check asks for.
const HITS: u64 = 40;

impl Sample {
    /// Holds the documents against `made` (see the module); a dataset without them fails.
    ///
    /// # Errors
    /// [`SampleError`] when the database cannot be read.
    pub(crate) async fn check_documents(
        &self,
        (made, biggest): (Option<&Made>, &str),
        hasher: &mut std::collections::hash_map::DefaultHasher,
        problems: &mut Vec<String>,
    ) -> Result<(), SampleError> {
        let Some(made) = made else {
            problems.push("the dataset has no documents".to_owned());
            return Ok(());
        };
        let storage = &self.storage;
        let (mut folders, mut pages, mut files) = (0_usize, 0_usize, 0_usize);
        let mut biggest_id = None;
        for project in storage.project_tree().await? {
            let (held, places) = places_of(storage, project.id).await?;
            if held > DOCUMENTS_PER_PROJECT_MAX as u64 {
                problems.push(format!(
                    "the project {} holds {held} documents",
                    project.short_name
                ));
            }
            folders += places.len() - 1;
            let mut sizes = Vec::new();
            for (place, entries) in &places {
                if entries.len() > FOLDER_CHILDREN_MAX {
                    problems.push(format!(
                        "a folder of {} holds {} entries",
                        project.short_name,
                        entries.len()
                    ));
                }
                pages += entries
                    .iter()
                    .filter(|each| each.kind == EntryKind::Page)
                    .count();
                files += entries
                    .iter()
                    .filter(|each| each.kind == EntryKind::File)
                    .count();
                if place.is_some() {
                    sizes.push(entries.len());
                }
            }
            if project.short_name.as_str() == biggest {
                biggest_id = Some(project.id);
                let first = sizes.iter().copied().max().unwrap_or(0);
                if usize::try_from(held).unwrap_or(usize::MAX) != made.biggest
                    || first != made.first_folder
                {
                    problems.push(format!(
                        "the biggest project holds {held} documents and its fullest folder {first}, not {} and {}",
                        made.biggest, made.first_folder
                    ));
                }
            }
        }
        let counted = (folders, pages, files);
        counted.hash(hasher);
        if counted != (made.folders, made.pages, made.files) {
            problems.push(format!(
                "there are {folders} folders, {pages} pages and {files} files, not {}, {} and {}",
                made.folders, made.pages, made.files
            ));
        }
        if let Some(project) = biggest_id {
            self.check_document_links(made, project, problems).await?;
            self.check_document_search(project, files, problems).await?;
        }
        Ok(())
    }

    /// The first issue has its pages, the page of chips its links and the other page its versions.
    async fn check_document_links(
        &self,
        made: &Made,
        project: ProjectId,
        problems: &mut Vec<String>,
    ) -> Result<(), SampleError> {
        let storage = &self.storage;
        if let Some(issue) = made.first_issue {
            let linked = storage
                .documents_of_issue(issue, None, 0, READ_AT_MOST)
                .await?;
            // The page of chips names the first issue too.
            if linked.len() != made.naming + 1 {
                problems.push(format!(
                    "the first issue of the biggest project has {} documents, not {}",
                    linked.len(),
                    made.naming + 1
                ));
            }
        }
        let top = storage
            .read_snapshot(move |transaction| {
                Box::pin(AuthStorage::child_documents_in(transaction, project, None))
            })
            .await?;
        let named = |name: &str| top.iter().find(|each| each.name == name);
        let chips = match named(&made.chips.0) {
            Some(page) => storage
                .links_of_document(page.id)
                .await?
                .iter()
                .filter(|link| link.kind == LinkKind::MentionedIn)
                .map(|link| link.issue)
                .collect::<BTreeSet<_>>()
                .len(),
            None => 0,
        };
        if chips != made.chips.1 {
            problems.push(format!(
                "the page of chips is linked to {chips} issues, not {}",
                made.chips.1
            ));
        }
        let versions = match named(&made.versions.0) {
            Some(page) => storage
                .versions_of(page.id, None, READ_AT_MOST)
                .await?
                .len(),
            None => 0,
        };
        if versions != made.versions.1 {
            problems.push(format!(
                "the page with versions has {versions}, not {}",
                made.versions.1
            ));
        }
        Ok(())
    }

    /// Every file has its text read, and a word that stands only in the lines finds a file.
    async fn check_document_search(
        &self,
        project: ProjectId,
        files: usize,
        problems: &mut Vec<String>,
    ) -> Result<(), SampleError> {
        let storage = &self.storage;
        let unread = storage.newest_files_without_text().await?.len();
        if unread > 0 {
            problems.push(format!("{unread} files have no text read from them"));
        }
        let found = storage
            .search_documents(&DocumentSearch {
                text: FILE_ONLY_WORD.to_owned(),
                sight: vec![DocumentSight {
                    project,
                    hidden_folders: BTreeSet::new(),
                    hidden_documents: BTreeSet::new(),
                }],
                only_names: false,
                after: None,
                limit: HITS,
                began: std::time::Instant::now(),
            })
            .await
            .map_err(|error| SampleError::Large(format!("the search of documents: {error:?}")))?;
        if files > 0 && found.iter().all(|hit| hit.kind != EntryKind::File) {
            problems.push(format!(
                "the search of documents for {FILE_ONLY_WORD} finds no file of the biggest project"
            ));
        }
        Ok(())
    }
}

/// The documents a project holds outside the trash, and the entries of its top and of each folder
/// at the top, in one read.
async fn places_of(
    storage: &AuthStorage,
    project: ProjectId,
) -> Result<(u64, Vec<(Option<FolderId>, Vec<Document>)>), SampleError> {
    Ok(storage
        .read_snapshot(move |transaction| {
            Box::pin(async move {
                let held = AuthStorage::documents_outside_trash(transaction, project).await?;
                let mut places = vec![(
                    None,
                    AuthStorage::child_documents_in(transaction, project, None).await?,
                )];
                for folder in AuthStorage::child_folders_in(transaction, project, None).await? {
                    let entries =
                        AuthStorage::child_documents_in(transaction, project, Some(folder.id))
                            .await?;
                    places.push((Some(folder.id), entries));
                }
                Ok((held, places))
            })
        })
        .await?)
}
