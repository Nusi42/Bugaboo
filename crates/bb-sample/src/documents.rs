//! Documents in the sample (M11 part 10, DOC-01 to DOC-08, architecture §11): folders, pages and
//! files in every project and most in the handbook; a page that names issues of the chain of part
//! 9 and one the colleague may not see, saved seven times by two people with a change note each; a
//! page made from its ready-made page; a folder restricted to a group made for it and kept from the
//! assistant; a file whose words stand only inside it, locked by its person; a page in the trash.
//!
//! Everything goes through the use cases the screens call, one change a second of the sample's
//! clock; the previews and the text of the files are made by the jobs, as on a server. The names
//! and texts are `issues.work.documents` of `tools/dev/sample.json`.

use std::collections::BTreeMap;

use bb_app::context::SystemIds;
use bb_app::documents::{
    CreateDocument, DeleteDocument, FileLockChange, FinishDocumentUpload, ReadyMadePagesQuery,
    RestrictDocument, SavePage, StartDocumentUploadQuery, create_document, delete_document,
    finish_document_upload, lock_file, ready_made_pages, restrict_document, save_page,
    start_document_upload,
};
use bb_app::editing::{TakeLockQuery, take_lock};
use bb_app::files::{SendPartQuery, send_part};
use bb_app::issues::{IssueQuery, issue};
use bb_app::people::{AddGroupMember, CreateGroup, add_group_member, create_group};
use bb_core::document::{EntryKind, PAGE_PART};
use bb_core::edit::EditWhat;
use bb_core::event::EntityRef;
use bb_core::id::{EditorId, IssueId, LockToken, ReadyMadePageId, UploadId};
use bb_core::technical::TechnicalName;
use bb_dev_words::sample::DocumentsPlan;
use bb_files::fixtures::text_pdf;
use serde_json::Value;

use crate::error::{SampleError, Step};
use crate::generate::{ADMINISTRATOR, World};
use crate::issues::Maker;
use crate::issues_setup::{id_in, json};
use crate::relation_chains::Chained;

/// The placeholder of the first line of the page that stands for the issue the colleague may not
/// see (`tools/dev/sample.json`, `issues.work.documents.page`).
const HIDDEN: &str = "hidden";

/// A document as it was made: its address and its version.
pub(crate) struct Made {
    pub(crate) address: String,
    pub(crate) version: i64,
    record: Value,
}

/// What a use case answered about a document, as the sample keeps it.
fn made_of(answer: &Value) -> Result<Made, SampleError> {
    Ok(Made {
        address: answer["id"]
            .as_str()
            .ok_or_else(|| SampleError::NotMade(answer.to_string()))?
            .to_owned(),
        version: answer["version"].as_i64().unwrap_or(1),
        record: answer["record"].clone(),
    })
}

/// What a new folder or page starts with.
#[derive(Default)]
pub(crate) struct Content<'a> {
    /// The text of a page.
    pub(crate) text: Option<&'a str>,
    /// The change note of its first version.
    pub(crate) note: Option<&'a str>,
    /// The ready-made page it is made from.
    pub(crate) ready_made: Option<ReadyMadePageId>,
}

impl<'a> Content<'a> {
    /// A page with this text.
    pub(crate) fn text(text: &'a str) -> Self {
        Self {
            text: Some(text),
            ..Self::default()
        }
    }
}

/// Where a document goes: its project, and the address of its folder when it is in one.
pub(crate) type Place<'a> = (&'a str, Option<String>);

impl Maker<'_, '_> {
    /// Part 10 (see the module), after the issues of part 9 the page names.
    pub(crate) async fn set_up_documents(
        &mut self,
        plan: &DocumentsPlan,
        chained: &Chained,
    ) -> Result<(), SampleError> {
        let folders = self.create_folders(plan).await?;
        let folder_of =
            |project: &str, name: Option<&str>| -> Result<Option<String>, SampleError> {
                name.map(|name| {
                    folders
                        .get(&(project.to_owned(), name.to_owned()))
                        .cloned()
                        .ok_or_else(|| SampleError::NotMade(name.to_owned()))
                })
                .transpose()
            };
        for page in &plan.pages {
            let person = self.author_of(page.by.as_deref())?;
            let place = (
                page.project.as_str(),
                folder_of(&page.project, page.folder.as_deref())?,
            );
            self.create_document(
                person,
                place,
                (EntryKind::Page, &page.name),
                Content::text(&page.text),
            )
            .await?;
        }
        let ready = &plan.ready_made;
        let template = self.ready_made_named(&ready.name).await?;
        let place = (
            ready.project.as_str(),
            folder_of(&ready.project, Some(&ready.folder))?,
        );
        self.create_document(
            self.person_named(&ready.by)?,
            place,
            (EntryKind::Page, &ready.name),
            Content {
                ready_made: Some(template),
                ..Content::default()
            },
        )
        .await?;
        self.restrict(plan, &folders).await?;
        let mut files = BTreeMap::new();
        for file in &plan.files {
            let person = self.author_of(file.by.as_deref())?;
            let lines: Vec<&str> = file.lines.iter().map(String::as_str).collect();
            let place = (
                file.project.as_str(),
                folder_of(&file.project, file.folder.as_deref())?,
            );
            let made = self
                .upload(person, place, &file.name, text_pdf(&lines))
                .await?;
            files.insert(file.name.clone(), (file.project.clone(), made));
        }
        self.write_the_page(plan, chained, &folders).await?;
        let (project, locked) = files
            .get(&plan.locked.file)
            .ok_or_else(|| SampleError::NotMade(plan.locked.file.clone()))?;
        self.lock(self.person_named(&plan.locked.by)?, project, locked)
            .await?;
        self.trash_a_page(plan, &folders).await?;
        // The previews and the text of the files, as the jobs of a server make them.
        self.run_the_jobs().await
    }

    /// The person who makes a document: the one named, or the administrator.
    fn author_of(&self, by: Option<&str>) -> Result<usize, SampleError> {
        by.map_or(Ok(ADMINISTRATOR), |name| self.person_named(name))
    }

    /// The folders of the plan, as the administrator: their addresses by project and name.
    async fn create_folders(
        &self,
        plan: &DocumentsPlan,
    ) -> Result<BTreeMap<(String, String), String>, SampleError> {
        let mut folders = BTreeMap::new();
        for folder in &plan.folders {
            let made = self
                .create_document(
                    ADMINISTRATOR,
                    (folder.project.as_str(), None),
                    (EntryKind::Folder, &folder.name),
                    Content::default(),
                )
                .await?;
            folders.insert((folder.project.clone(), folder.name.clone()), made.address);
        }
        Ok(folders)
    }

    /// Makes a folder or a page as the person at `person`.
    async fn create_document(
        &self,
        person: usize,
        place: Place<'_>,
        kind_and_name: (EntryKind, &str),
        content: Content<'_>,
    ) -> Result<Made, SampleError> {
        let token = self.world.session_of(person).await?;
        self.world.tick();
        self.world
            .create_document(token, place, kind_and_name, content)
            .await
    }

    /// The ready-made page with this name.
    async fn ready_made_named(&self, name: &str) -> Result<ReadyMadePageId, SampleError> {
        let token = self.world.session_of(ADMINISTRATOR).await?;
        let pages = json(
            ready_made_pages(
                &self.world.services.ctx(self.world.request()),
                ReadyMadePagesQuery {
                    session_token: token,
                },
            )
            .await,
            Step::Documents,
        )?;
        let page = pages["items"]
            .as_array()
            .and_then(|items| items.iter().find(|item| item["name"] == name))
            .ok_or_else(|| SampleError::NotMade(name.to_owned()))?;
        id_in(page, "id")
    }

    /// The group of the restricted folder with its members, then the restriction, kept from the
    /// assistant, as the administrator.
    async fn restrict(
        &self,
        plan: &DocumentsPlan,
        folders: &BTreeMap<(String, String), String>,
    ) -> Result<(), SampleError> {
        let restricted = &plan.restricted;
        let token = self.world.session_of(ADMINISTRATOR).await?;
        let ctx = self.world.services.ctx(self.world.request());
        self.world.tick();
        create_group(
            &ctx,
            CreateGroup {
                session_token: token.clone(),
                name: restricted.group.clone(),
            },
        )
        .await
        .map_err(|error| SampleError::step(Step::Group, &error))?;
        let group = self.world.group_named(&restricted.group).await?;
        for member in &restricted.members {
            let person = self.world.people[self.person_named(member)?].id;
            self.world.tick();
            add_group_member(
                &ctx,
                AddGroupMember {
                    session_token: token.clone(),
                    group,
                    person,
                },
            )
            .await
            .map_err(|error| SampleError::step(Step::GroupMember, &error))?;
        }
        let entry = folders
            .get(&(restricted.project.clone(), restricted.folder.clone()))
            .ok_or_else(|| SampleError::NotMade(restricted.folder.clone()))?;
        let token = self.world.session_of(ADMINISTRATOR).await?;
        self.world.tick();
        json(
            restrict_document(
                &self.world.services.ctx(self.world.request()),
                RestrictDocument {
                    session_token: token,
                    project: restricted.project.clone(),
                    entry: entry.clone(),
                    version: 1,
                    groups: vec![group],
                    kept_from_ai: true,
                },
            )
            .await,
            Step::Documents,
        )
        .map(drop)
    }

    /// Uploads a new file as the person at `person`: start, one part, finish.
    async fn upload(
        &self,
        person: usize,
        place: Place<'_>,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<Made, SampleError> {
        let token = self.world.session_of(person).await?;
        self.world.tick();
        self.world.upload(token, place, name, bytes).await
    }

    /// The Issue ID an issue has now, as the administrator reads it.
    async fn key_of(&self, token: &str, id: IssueId) -> Result<String, SampleError> {
        let answer = json(
            issue(
                &self.world.services.ctx(self.world.request()),
                IssueQuery {
                    session_token: token.to_owned(),
                    issue: id.to_string(),
                },
            )
            .await,
            Step::Documents,
        )?;
        answer["issue"]["key"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| SampleError::NotMade(id.to_string()))
    }

    /// The page that names issues: made by the first writer with the first line, then saved by
    /// the writers in turn, a line more each time, each save under the edit lock of the page with
    /// its change note.
    async fn write_the_page(
        &self,
        plan: &DocumentsPlan,
        chained: &Chained,
        folders: &BTreeMap<(String, String), String>,
    ) -> Result<(), SampleError> {
        let page = &plan.page;
        let token = self.world.session_of(ADMINISTRATOR).await?;
        let mut keys = BTreeMap::new();
        for number in plan.named_numbers() {
            let id = chained
                .chain
                .get(&number)
                .copied()
                .ok_or_else(|| SampleError::NotMade(number.to_string()))?;
            keys.insert(number.to_string(), self.key_of(&token, id).await?);
        }
        let hidden = chained
            .hidden
            .first()
            .copied()
            .ok_or_else(|| SampleError::NotMade(HIDDEN.to_owned()))?;
        keys.insert(HIDDEN.to_owned(), self.key_of(&token, hidden).await?);
        let writer = |number: usize| {
            page.writers
                .get(number % page.writers.len().max(1))
                .ok_or_else(|| SampleError::NotMade(page.name.clone()))
                .and_then(|name| self.person_named(name))
        };
        let folder = folders
            .get(&(page.project.clone(), page.folder.clone()))
            .cloned();
        let mut made = self
            .create_document(
                writer(0)?,
                (page.project.as_str(), folder),
                (EntryKind::Page, &page.name),
                Content {
                    text: Some(&plan.page_text(1, &keys)),
                    note: page.notes.first().map(String::as_str),
                    ready_made: None,
                },
            )
            .await?;
        for number in 2..=page.lines.len() {
            let note = page.notes.get(number - 1).cloned();
            made = self
                .save(
                    writer(number - 1)?,
                    page.project.as_str(),
                    &made,
                    (plan.page_text(number, &keys), note),
                )
                .await?;
        }
        Ok(())
    }

    /// Saves a new text of a page as the person at `person`, under the edit lock of the page.
    async fn save(
        &self,
        person: usize,
        project: &str,
        page: &Made,
        text_and_note: (String, Option<String>),
    ) -> Result<Made, SampleError> {
        let token = self.world.session_of(person).await?;
        self.world.tick();
        self.world.save(token, project, page, text_and_note).await
    }

    /// *Lock for editing* of a file, as the person at `person`.
    async fn lock(&self, person: usize, project: &str, file: &Made) -> Result<(), SampleError> {
        let token = self.world.session_of(person).await?;
        self.world.tick();
        json(
            lock_file(
                &self.world.services.ctx(self.world.request()),
                FileLockChange {
                    session_token: token,
                    project: project.to_owned(),
                    document: file.address.clone(),
                    version: Some(file.version),
                },
            )
            .await,
            Step::Documents,
        )
        .map(drop)
    }

    /// A page made and deleted into the trash by its person.
    async fn trash_a_page(
        &self,
        plan: &DocumentsPlan,
        folders: &BTreeMap<(String, String), String>,
    ) -> Result<(), SampleError> {
        let trashed = &plan.trashed;
        let person = self.person_named(&trashed.by)?;
        let folder = folders
            .get(&(trashed.project.clone(), trashed.folder.clone()))
            .cloned();
        let made = self
            .create_document(
                person,
                (trashed.project.as_str(), folder),
                (EntryKind::Page, &trashed.name),
                Content::text(&trashed.text),
            )
            .await?;
        let token = self.world.session_of(person).await?;
        self.world.tick();
        json(
            delete_document(
                &self.world.services.ctx(self.world.request()),
                DeleteDocument {
                    session_token: token,
                    project: trashed.project.clone(),
                    entry: made.address,
                },
            )
            .await,
            Step::Documents,
        )
        .map(drop)
    }
}

impl World<'_> {
    /// Makes a folder or a page in the session `token`, at the moment the clock shows (the caller
    /// moves it on).
    pub(crate) async fn create_document(
        &self,
        token: String,
        (project, folder): Place<'_>,
        (kind, name): (EntryKind, &str),
        content: Content<'_>,
    ) -> Result<Made, SampleError> {
        let answer = json(
            create_document(
                &self.services.ctx(self.request()),
                CreateDocument {
                    session_token: token,
                    project: project.to_owned(),
                    kind,
                    name: name.to_owned(),
                    folder,
                    text: content.text.map(str::to_owned),
                    note: content.note.map(str::to_owned),
                    ready_made: content.ready_made,
                },
            )
            .await,
            Step::Documents,
        )?;
        made_of(&answer)
    }

    /// Uploads a new file in the session `token`: start, one part, finish, at the moment the clock
    /// shows.
    pub(crate) async fn upload(
        &self,
        token: String,
        (project, folder): Place<'_>,
        name: &str,
        bytes: Vec<u8>,
    ) -> Result<Made, SampleError> {
        let ctx = self.services.ctx(self.request());
        let started = json(
            start_document_upload(
                &ctx,
                StartDocumentUploadQuery {
                    session_token: token.clone(),
                    project: project.to_owned(),
                    folder,
                    document: None,
                    name: name.to_owned(),
                    size: bytes.len() as u64,
                },
            )
            .await,
            Step::Documents,
        )?;
        let upload: UploadId = id_in(&started, "id")?;
        json(
            send_part(
                &ctx,
                SendPartQuery {
                    session_token: token.clone(),
                    upload,
                    offset: 0,
                    bytes,
                },
            )
            .await,
            Step::Documents,
        )?;
        let finished = json(
            finish_document_upload(
                &ctx,
                FinishDocumentUpload {
                    session_token: token,
                    upload,
                    note: None,
                    keep_locked: false,
                },
            )
            .await,
            Step::Documents,
        )?;
        made_of(&finished)
    }

    /// Saves a new text of a page in the session `token`, under the edit lock of the page: the lock
    /// is taken at the moment the clock shows, the page saved a second later.
    pub(crate) async fn save(
        &self,
        token: String,
        project: &str,
        page: &Made,
        (text, note): (String, Option<String>),
    ) -> Result<Made, SampleError> {
        let ctx = self.services.ctx(self.request());
        let record: EntityRef = serde_json::from_value(page.record.clone())
            .map_err(|error| SampleError::step(Step::Documents, &error))?;
        let what = EditWhat {
            record,
            part: TechnicalName::new(PAGE_PART)
                .map_err(|error| SampleError::step(Step::Documents, &error))?,
        };
        let outcome = json(
            take_lock(
                &ctx,
                TakeLockQuery {
                    session_token: token.clone(),
                    what,
                    editor: EditorId::generate(&mut SystemIds),
                },
            )
            .await,
            Step::Editing,
        )?;
        let lock_token: LockToken = id_in(&outcome, "token")?;
        self.tick();
        let saved = json(
            save_page(
                &ctx,
                SavePage {
                    session_token: token,
                    project: project.to_owned(),
                    document: page.address.clone(),
                    text,
                    version: page.version,
                    lock_token,
                    note,
                },
            )
            .await,
            Step::Documents,
        )?;
        made_of(&saved)
    }
}
