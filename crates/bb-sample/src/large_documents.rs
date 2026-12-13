//! The documents of the large dataset (architecture §11, *Large dataset*, DOC-01 to DOC-05,
//! PERF-01): folders, pages and files in the biggest project and the next ones by short name, as
//! many as `large.documents` of `tools/dev/sample.json` says for the number of issues.
//!
//! The biggest project holds as many documents as a project may (`DOCUMENTS_PER_PROJECT_MAX`) when
//! there are enough, and its first folder as many entries as a folder may (`FOLDER_CHILDREN_MAX`).
//! At its top are two pages the benchmarks open: one that names the first issues of the project,
//! each a chip, and one saved until it has many versions. Some of its pages name its first issue,
//! so that issue has documents. Every page and file holds sentences the search of documents finds.
//!
//! Everything is made by the use cases the screens call, as the administrator; the previews and the
//! text of the files are made by the jobs, and the text index reads the documents from the events,
//! as on a server.

use std::fmt::Write as _;

use bb_app::documents::DocumentStore as _;
use bb_app::ports::ChangeStore as _;
use bb_app::projects::ProjectStore as _;
use bb_app::workflows::{StatusFilter, WorkflowStore as _};
use bb_core::document::{DOCUMENTS_PER_PROJECT_MAX, EntryKind, FOLDER_CHILDREN_MAX};
use bb_core::id::IssueId;
use bb_core::readable_id::ReadableId;
use bb_dev_words::LargeDocuments;
use bb_files::fixtures::text_pdf;
use bb_store::AuthStorage;
use serde::Deserialize;

use crate::documents::Content;
use crate::error::{SampleError, Step};
use crate::generate::World;

/// How many documents are made in one second of the clock: one a second would move the clock
/// through most of a day at the full scale, past the end of the dataset.
const TICKS_EVERY: usize = 100;

/// The words of the documents (`[documents]` of `data/large.toml`).
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct DocumentWords {
    /// What a folder is called, before its number.
    areas: Vec<String>,
    /// What a page or a file is called, before its number.
    topics: Vec<String>,
    /// Sentences of pages and files.
    lines: Vec<String>,
}

/// Where the documents of one project go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Share {
    /// How many documents each folder holds, in the order the folders are made.
    pub(crate) folders: Vec<usize>,
    /// Every how many documents one is a file (0: none is).
    pub(crate) file_every: usize,
}

impl Share {
    /// How many documents the folders hold together.
    pub(crate) fn documents(&self) -> usize {
        self.folders.iter().sum()
    }
}

/// A word that stands in `lines` of the words and in no comment: the check finds a file by it, so
/// the text of the files is read and in the index.
pub(crate) const FILE_ONLY_WORD: &str = "restart";

/// The pages at the top of the biggest project that the benchmarks open: a page that names issues
/// and a page with many versions.
pub(crate) const SPECIAL_PAGES: usize = 2;

/// How the documents of a dataset with `issues` issues are spread over `projects` projects (the
/// biggest first), by `plan`. Pure, so the numbers are held against the limits in the tests.
pub(crate) fn spread(plan: &LargeDocuments, issues: u32, projects: usize) -> Vec<Share> {
    let per_thousand = |count: u32| (u64::from(issues) * u64::from(count) / 1000) as usize;
    let (pages, files) = (
        per_thousand(plan.pages_per_1000),
        per_thousand(plan.files_per_1000),
    );
    let total = pages + files;
    let file_every = if files == 0 { 0 } else { total.div_ceil(files) };
    let projects = projects.min(plan.projects as usize).max(1);
    let biggest = (total * plan.biggest_percent as usize / 100).min(DOCUMENTS_PER_PROJECT_MAX);
    let others = projects - 1;
    let rest = total.saturating_sub(biggest);
    let per_folder = (plan.per_folder as usize).clamp(1, FOLDER_CHILDREN_MAX);
    let mut shares = Vec::with_capacity(projects);
    // The biggest project: its special pages, then a full first folder, then folders of `per_folder`.
    let in_folders = biggest.saturating_sub(SPECIAL_PAGES);
    let first = in_folders.min(FOLDER_CHILDREN_MAX);
    let mut folders = vec![first];
    folders.extend(chunks(in_folders - first, per_folder));
    shares.push(Share {
        folders,
        file_every,
    });
    for at in 0..others {
        let count =
            (rest / others + usize::from(at < rest % others)).min(DOCUMENTS_PER_PROJECT_MAX);
        shares.push(Share {
            folders: chunks(count, per_folder),
            file_every,
        });
    }
    shares
}

/// `count` documents in folders of `size`, the last one holding the rest.
fn chunks(count: usize, size: usize) -> Vec<usize> {
    let mut folders = vec![size; count / size];
    if !count.is_multiple_of(size) {
        folders.push(count % size);
    }
    folders
}

/// What the documents of the dataset are: for the check and its fingerprint.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Made {
    /// Folders, pages and files made.
    pub(crate) folders: usize,
    pub(crate) pages: usize,
    pub(crate) files: usize,
    /// How many documents the biggest project holds, and its first folder.
    pub(crate) biggest: usize,
    pub(crate) first_folder: usize,
    /// The first issue of the biggest project, and how many pages name it.
    pub(crate) first_issue: Option<IssueId>,
    pub(crate) naming: usize,
    /// The page of chips and how many issues it names, and the page with versions and how many it
    /// has.
    pub(crate) chips: (String, usize),
    pub(crate) versions: (String, usize),
}

/// One project's documents being made.
struct Writing<'a, 'w> {
    world: &'a World<'w>,
    token: String,
    words: &'a DocumentWords,
    made: Made,
    /// Documents made since the clock moved last.
    since_tick: usize,
}

/// Makes the documents of the large dataset (see the module) in the session `token` of the
/// administrator, for a dataset of `issues` issues whose biggest project is `biggest`, then runs the
/// jobs that make the previews and the text of the files and catches the text index up.
///
/// # Errors
/// The step that failed; [`SampleError::Large`] when the biggest project has too few issues.
pub(crate) async fn create(
    world: &World<'_>,
    token: &str,
    (plan, issues): (&LargeDocuments, u32),
    words: &DocumentWords,
    biggest: &str,
) -> Result<Made, SampleError> {
    let tree = world.storage.project_tree().await?;
    let mut names: Vec<String> = tree
        .iter()
        .map(|project| project.short_name.to_string())
        .filter(|name| name != biggest)
        .collect();
    names.sort();
    names.insert(0, biggest.to_owned());
    let shares = spread(plan, issues, names.len());
    let biggest_id = tree
        .iter()
        .find(|project| project.short_name.as_str() == biggest)
        .map(|project| (project.id, project.short_name.clone()))
        .ok_or_else(|| SampleError::Large(format!("the project {biggest} is missing")))?;
    let project = biggest_id.0;
    let already = world
        .storage
        .read_snapshot(move |transaction| {
            Box::pin(AuthStorage::documents_outside_trash(transaction, project))
        })
        .await?;
    if already > 0 {
        return Err(SampleError::Large(format!(
            "the project {biggest} has documents already"
        )));
    }
    let firsts = world
        .storage
        .live_issues_after(
            Some(vec![biggest_id.0]),
            None,
            StatusFilter::Any,
            None,
            (plan.chip_issues as usize).max(1),
        )
        .await?;
    let keys: Vec<String> = firsts
        .iter()
        .map(|issue| ReadableId::new(biggest_id.1.clone(), issue.code.clone()).to_string())
        .collect();
    let first_key = keys
        .first()
        .cloned()
        .ok_or_else(|| SampleError::Large(format!("the project {biggest} has no issues")))?;
    let mut writing = Writing {
        world,
        token: token.to_owned(),
        words,
        made: Made {
            biggest: held(&shares, 0),
            first_folder: shares
                .first()
                .and_then(|share| share.folders.first().copied())
                .unwrap_or(0),
            first_issue: firsts.first().map(|issue| issue.id),
            chips: (plan.chips_page.clone(), keys.len()),
            versions: (plan.versions_page.clone(), plan.versions as usize),
            ..Made::default()
        },
        since_tick: 0,
    };
    writing.special_pages(biggest, plan, &keys).await?;
    for (at, (project, share)) in names.iter().zip(&shares).enumerate() {
        let naming = (at == 0).then_some((first_key.as_str(), plan.naming_percent));
        writing.project(project, share, naming).await?;
    }
    // The previews and the text of the files, as the jobs of a server make them; the text index
    // reads the new documents from their events.
    world.run_the_jobs().await?;
    world
        .services
        .ctx(world.request())
        .catch_up_text_index()
        .await
        .map_err(|error| SampleError::step(Step::TextIndex, &error))?;
    Ok(writing.made)
}

impl Writing<'_, '_> {
    /// A word of `words` by number, the same every time.
    fn pick(words: &[String], number: usize) -> &str {
        words
            .get(number % words.len().max(1))
            .map_or("", String::as_str)
    }

    /// The text of page `number`: a heading and two lines of the words, and the Issue ID it names.
    fn page_text(&self, name: &str, number: usize, naming: Option<&str>) -> String {
        let lines = &self.words.lines;
        let mut text = format!(
            "# {name}\n\n{}\n\n{}\n",
            Self::pick(lines, number),
            Self::pick(lines, number / lines.len().max(1) + 1),
        );
        if let Some(key) = naming {
            let _ = write!(text, "\nSee {key}.\n");
        }
        text
    }

    /// Counts a document about to be made, and moves the clock on a second before every
    /// [`TICKS_EVERY`]-th.
    fn counted(&mut self) {
        if self.since_tick == 0 {
            self.world.tick();
        }
        self.since_tick = (self.since_tick + 1) % TICKS_EVERY;
    }

    /// The two pages at the top of the biggest project: one naming `keys`, each a chip, and one
    /// saved until it has `plan.versions` versions.
    async fn special_pages(
        &mut self,
        project: &str,
        plan: &LargeDocuments,
        keys: &[String],
    ) -> Result<(), SampleError> {
        let named = keys
            .iter()
            .map(|key| format!("- {key}"))
            .collect::<Vec<_>>()
            .join("\n");
        let text = format!("# {}\n\n{named}\n", Self::pick(&self.words.topics, 0));
        let name = plan.chips_page.clone();
        self.counted();
        self.world
            .create_document(
                self.token.clone(),
                (project, None),
                (EntryKind::Page, &name),
                Content::text(&text),
            )
            .await?;
        let name = plan.versions_page.clone();
        self.counted();
        let mut page = self
            .world
            .create_document(
                self.token.clone(),
                (project, None),
                (EntryKind::Page, &name),
                Content::text(&self.page_text(&name, 0, None)),
            )
            .await?;
        for number in 1..plan.versions as usize {
            let text = self.page_text(&name, number, None);
            // Every version a moment of its own, as people save one after another.
            self.world.tick();
            page = self
                .world
                .save(self.token.clone(), project, &page, (text, None))
                .await?;
        }
        self.made.pages += SPECIAL_PAGES;
        Ok(())
    }

    /// The folders of one project and the documents in them; with `naming`, every page of a share
    /// of 100 names that issue.
    async fn project(
        &mut self,
        project: &str,
        share: &Share,
        naming: Option<(&str, u32)>,
    ) -> Result<(), SampleError> {
        let mut number = 0_usize;
        for (at, count) in share.folders.iter().enumerate() {
            let name = format!("{} {}", Self::pick(&self.words.areas, at), at + 1);
            self.counted();
            let folder = self
                .world
                .create_document(
                    self.token.clone(),
                    (project, None),
                    (EntryKind::Folder, &name),
                    Content::default(),
                )
                .await?;
            self.made.folders += 1;
            for _ in 0..*count {
                number += 1;
                self.counted();
                let place = (project, Some(folder.address.clone()));
                let topic = Self::pick(&self.words.topics, number);
                if share.file_every > 0 && number.is_multiple_of(share.file_every) {
                    let lines = [
                        topic,
                        Self::pick(&self.words.lines, number),
                        Self::pick(&self.words.lines, number + 1),
                    ];
                    self.world
                        .upload(
                            self.token.clone(),
                            place,
                            &format!("{topic} {number}.pdf"),
                            text_pdf(&lines),
                        )
                        .await?;
                    self.made.files += 1;
                } else {
                    let names_it = naming.and_then(|(key, percent)| {
                        (percent > 0 && number.is_multiple_of(100 / percent.min(100) as usize))
                            .then_some(key)
                    });
                    let name = format!("{topic} {number}");
                    self.made.naming += usize::from(names_it.is_some());
                    self.world
                        .create_document(
                            self.token.clone(),
                            place,
                            (EntryKind::Page, &name),
                            Content::text(&self.page_text(&name, number, names_it)),
                        )
                        .await?;
                    self.made.pages += 1;
                }
            }
        }
        Ok(())
    }
}

/// How many documents a project of `shares` holds in all, the special pages of the biggest
/// included.
pub(crate) fn held(shares: &[Share], at: usize) -> usize {
    shares.get(at).map_or(0, Share::documents) + if at == 0 { SPECIAL_PAGES } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> LargeDocuments {
        bb_dev_words::sample::Layout::bundled()
            .unwrap()
            .large
            .documents
    }

    #[test]
    fn perf_01_the_full_dataset_has_a_full_project_and_a_full_folder() {
        let shares = spread(&plan(), 1_000_000, 2_500);
        let total: usize = (0..shares.len()).map(|at| held(&shares, at)).sum();
        assert_eq!(total, 60_000, "50,000 pages and 10,000 files");
        assert_eq!(held(&shares, 0), DOCUMENTS_PER_PROJECT_MAX);
        assert_eq!(shares[0].folders[0], FOLDER_CHILDREN_MAX);
        assert_eq!(shares[0].file_every, 6, "one document in six is a file");
        assert_eq!(shares.len(), plan().projects as usize);
    }

    #[test]
    fn perf_01_no_project_and_no_folder_holds_more_than_it_may() {
        for issues in [0, 1, 3_000, 20_000, 1_000_000, 5_000_000] {
            let shares = spread(&plan(), issues, 600);
            for (at, share) in shares.iter().enumerate() {
                assert!(held(&shares, at) <= DOCUMENTS_PER_PROJECT_MAX, "{issues}");
                assert!(share.folders.len() < FOLDER_CHILDREN_MAX, "{issues}");
                assert!(
                    share
                        .folders
                        .iter()
                        .all(|count| *count <= FOLDER_CHILDREN_MAX),
                    "{issues}"
                );
            }
        }
    }

    #[test]
    fn a_small_dataset_has_a_few_documents_in_fewer_projects() {
        let shares = spread(&plan(), 3_000, 5);
        assert_eq!(shares.len(), 5);
        let total: usize = shares.iter().map(Share::documents).sum::<usize>() + SPECIAL_PAGES;
        assert_eq!(total, 180, "150 pages and 30 files");
    }

    #[test]
    fn the_word_of_the_check_stands_in_the_lines_and_in_no_comment() {
        let words = crate::large_org::Words::read().unwrap();
        let has = |text: &str| text.to_lowercase().contains(FILE_ONLY_WORD);
        assert!(words.documents.lines.iter().any(|line| has(line)));
        assert!(!words.documents.topics.iter().any(|topic| has(topic)));
        assert!(!words.english.comments.iter().any(|comment| has(comment)));
        let search = plan().search_word;
        assert!(
            words
                .documents
                .topics
                .iter()
                .any(|topic| topic.to_lowercase().contains(&search))
        );
        assert!(
            words
                .documents
                .lines
                .iter()
                .any(|line| line.to_lowercase().contains(&search))
        );
    }

    #[test]
    fn folders_take_their_size_and_the_last_one_the_rest() {
        assert_eq!(chunks(0, 250), Vec::<usize>::new());
        assert_eq!(chunks(600, 250), vec![250, 250, 100]);
        assert_eq!(chunks(500, 250), vec![250, 250]);
    }
}
