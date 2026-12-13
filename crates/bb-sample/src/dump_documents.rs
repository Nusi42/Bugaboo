//! The part of the canonical dump that is about the documents (M11 part 10): what each project
//! holds outside the trash, the page that names issues with its versions and writers, the page
//! made from its ready-made page, the restricted folder with its group, the locked file, the trash
//! and the text read out of the files. Names, never IDs or addresses (both are random by design).
//!
//! TEST-SAMPLE-DATA holds it against the plan in `tools/dev/sample.json`
//! (`bb_dev_words::sample::DocumentsPlan`).

use std::collections::{BTreeMap, BTreeSet};

use bb_app::access::PolicyStore as _;
use bb_app::documents::{DocumentLinkStore as _, DocumentStore as _, RestrictionStore as _};
use bb_app::projects::ProjectStore as _;
use bb_core::document::{Document, EntryKind};
use bb_core::document_restriction::{DocumentSight, Restricted};
use bb_core::id::{IssueId, ProjectId};
use bb_core::issue::Issue;
use bb_dev_words::sample::{DocumentsPlan, Layout};
use jiff::Timestamp;
use serde::Serialize;
use serde_json::{Value, json};

use crate::error::SampleError;
use crate::generate::Sample;

/// More versions or trashed documents than a document or project of the sample has: read in one go.
const READ_AT_MOST: u64 = 1000;

/// How many folders, pages and files a project holds outside the trash.
#[derive(Debug, Default, Serialize)]
struct Counts {
    folders: u64,
    pages: u64,
    files: u64,
}

/// The documents in the sample.
#[derive(Debug, Default, Serialize)]
pub(crate) struct DumpDocuments {
    /// By the short name of the project.
    projects: BTreeMap<String, Counts>,
    page: Value,
    ready_made: Value,
    restricted: Value,
    /// The locked files and who holds each lock.
    locked: Vec<Value>,
    /// The documents in the trash, by project and name.
    trash: Vec<Value>,
    /// The files whose text holds the word of the plan that stands inside one file only.
    inside_only: Vec<String>,
    /// How many files have a text read out of them.
    texts_read: u64,
}

/// The sight of a reader of the project who sees every document: the dump counts them all.
fn everything(project: ProjectId) -> DocumentSight {
    DocumentSight {
        project,
        hidden_folders: BTreeSet::new(),
        hidden_documents: BTreeSet::new(),
    }
}

/// A document of a project outside the trash, with the short name of its project.
struct Live {
    project: String,
    document: Document,
}

impl Sample {
    /// Reads the documents from the store.
    pub(crate) async fn documents_of(
        &self,
        issues: &[Issue],
    ) -> Result<DumpDocuments, SampleError> {
        let plan = Layout::bundled()?.issues.work.documents;
        let mut dump = DumpDocuments::default();
        let mut live = Vec::new();
        for project in self.storage.project_tree().await? {
            let short_name = project.short_name.as_str().to_owned();
            let tree = self.storage.folder_tree(project.id).await?;
            let mut counts = Counts {
                folders: tree.len() as u64,
                ..Counts::default()
            };
            let places = std::iter::once(None).chain(tree.keys().copied().map(Some));
            for folder in places {
                for document in self
                    .storage
                    .seen_child_documents(folder, everything(project.id))
                    .await?
                {
                    match document.kind {
                        EntryKind::Page => counts.pages += 1,
                        EntryKind::File => counts.files += 1,
                        EntryKind::Folder => {}
                    }
                    live.push(Live {
                        project: short_name.clone(),
                        document,
                    });
                }
            }
            if counts.folders + counts.pages + counts.files > 0 {
                dump.projects.insert(short_name.clone(), counts);
            }
            dump.trash
                .extend(self.trashed_in(project.id, &short_name).await?);
            if let Some(restricted) = self.restricted_in(project.id).await? {
                dump.restricted = restricted;
            }
        }
        let named = |project: &str, name: &str| {
            live.iter()
                .find(|each| each.project == project && each.document.name == name)
                .map(|each| &each.document)
                .ok_or_else(|| SampleError::NotMade(name.to_owned()))
        };
        let page = named(&plan.page.project, &plan.page.name)?;
        dump.page = self.page_of(&plan, page, issues).await?;
        let ready = named(&plan.ready_made.project, &plan.ready_made.name)?;
        dump.ready_made = self.ready_made_of(ready).await?;
        self.files_of_documents(&mut dump, &plan, &live).await?;
        Ok(dump)
    }

    /// The page that names issues: its versions, writers, change notes and the issues of its own
    /// project it is linked to.
    async fn page_of(
        &self,
        plan: &DocumentsPlan,
        page: &Document,
        issues: &[Issue],
    ) -> Result<Value, SampleError> {
        let versions = self
            .storage
            .versions_of(page.id, None, READ_AT_MOST)
            .await?;
        let writers: BTreeSet<String> = versions
            .iter()
            .map(|version| self.name_of(version.author))
            .collect();
        let notes = versions
            .iter()
            .filter(|version| version.note.is_some())
            .count();
        let projects: BTreeMap<IssueId, ProjectId> = issues
            .iter()
            .map(|issue| (issue.id, issue.project))
            .collect();
        let links = self
            .storage
            .links_of_document(page.id)
            .await?
            .into_iter()
            .filter(|link| projects.get(&link.issue) == Some(&page.project))
            .count();
        Ok(json!({
            "name": plan.page.name,
            "versions": versions.len(),
            "writers": writers,
            "notes": notes,
            "links": links,
        }))
    }

    /// The page made from a ready-made page: whether its text is the text of the ready-made page
    /// of its name.
    async fn ready_made_of(&self, page: &Document) -> Result<Value, SampleError> {
        let text = self
            .storage
            .newest_version(page.id)
            .await?
            .and_then(|version| version.text);
        let same = self
            .storage
            .ready_made_pages()
            .await?
            .iter()
            .any(|ready| ready.name == page.name && Some(&ready.text) == text.as_ref());
        Ok(json!({ "name": page.name, "text_of_the_ready_made_page": same }))
    }

    /// The documents of the project in the trash, by name.
    async fn trashed_in(
        &self,
        project: ProjectId,
        short_name: &str,
    ) -> Result<Vec<Value>, SampleError> {
        let trashed = self
            .storage
            .seen_trashed_documents(everything(project), Timestamp::UNIX_EPOCH, READ_AT_MOST)
            .await?;
        Ok(trashed
            .iter()
            .map(|document| json!({ "project": short_name, "name": document.name }))
            .collect())
    }

    /// The restricted folder of the project, if it has one, with its groups and their people.
    async fn restricted_in(&self, project: ProjectId) -> Result<Option<Value>, SampleError> {
        let restrictions = self.storage.restrictions_of(vec![project]).await?;
        let Some((folder, restriction)) =
            restrictions
                .iter()
                .find_map(|restriction| match restriction.on {
                    Restricted::Folder(folder) => Some((folder, restriction)),
                    Restricted::Document(_) => None,
                })
        else {
            return Ok(None);
        };
        let name = self
            .storage
            .folder_by_id(folder)
            .await?
            .map(|folder| folder.name)
            .unwrap_or_default();
        let groups = self.storage.groups().await?;
        let mut names = Vec::new();
        let mut members = BTreeSet::new();
        for group in groups
            .iter()
            .filter(|group| restriction.groups.contains(&group.id))
        {
            names.push(group.name.clone());
            for member in self.storage.group_members(group.id).await? {
                members.insert(self.name_of(member.person));
            }
        }
        Ok(Some(json!({
            "folder": name,
            "groups": names,
            "members": members,
            "kept_from_ai": restriction.kept_from_ai,
        })))
    }

    /// The locks of the files, the files whose text holds the word that stands inside one file
    /// only, and how many files have a text.
    async fn files_of_documents(
        &self,
        dump: &mut DumpDocuments,
        plan: &DocumentsPlan,
        live: &[Live],
    ) -> Result<(), SampleError> {
        let files = live
            .iter()
            .filter(|each| each.document.kind == EntryKind::File)
            .map(|each| &each.document);
        for file in files {
            if let Some(lock) = self.storage.file_lock(file.id).await? {
                dump.locked
                    .push(json!({ "file": file.name, "by": self.name_of(lock.holder) }));
            }
            let hash = self
                .storage
                .newest_version(file.id)
                .await?
                .and_then(|version| version.file);
            let Some(hash) = hash else { continue };
            let Some(text) = self
                .storage
                .file_text(hash)
                .await?
                .and_then(|read| read.text)
            else {
                continue;
            };
            dump.texts_read += 1;
            if text.to_lowercase().contains(&plan.inside_only) {
                dump.inside_only.push(file.name.clone());
            }
        }
        Ok(())
    }
}
