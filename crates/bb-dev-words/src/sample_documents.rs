//! Documents in the sample (M11 part 10, DOC-01 to DOC-08): the plan of `issues.work.documents` in
//! `tools/dev/sample.json`, and what TEST-SAMPLE-DATA holds the part `issues.work.documents` of the
//! dump against, judged by [`DocumentsPlan::judge`] as part of
//! [`IssuePlan::problems`](crate::sample::IssuePlan::problems).

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::sample_issues::Judge;

/// Documents in every project, most of them in the handbook (M11 part 10).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentsPlan {
    /// The short name of the handbook, the project with most of the documents.
    pub handbook: String,
    /// The short name of the project of the page that names issues and of the restricted folder.
    pub project: String,
    /// The name of the colleague who may not see one of the issues the page names.
    pub colleague: String,
    /// The folders the administrator makes, each at the top of its project.
    pub folders: Vec<FolderPlan>,
    /// The pages, each with its one version.
    pub pages: Vec<PagePlan>,
    /// The files, each a PDF of its lines.
    pub files: Vec<FilePlan>,
    /// The page that names issues, with its versions.
    pub page: VersionedPage,
    /// The page made from the ready-made page of the same name.
    pub ready_made: PlacedPage,
    /// The folder restricted to a group.
    pub restricted: RestrictedFolder,
    /// The file that is locked, and by whom.
    pub locked: LockedFile,
    /// The page that is in the trash.
    pub trashed: TrashedPage,
    /// The word that stands in the text of one file and nowhere else.
    pub inside_only: String,
}

/// A folder at the top of a project.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderPlan {
    /// The short name of its project.
    pub project: String,
    /// Its name.
    pub name: String,
}

/// A page with one version.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PagePlan {
    /// The short name of its project.
    pub project: String,
    /// The name of its folder, or none for the top of the project.
    pub folder: Option<String>,
    /// Its name.
    pub name: String,
    /// The person who makes it; none for the administrator.
    #[serde(default)]
    pub by: Option<String>,
    /// Its text, in Markdown.
    pub text: String,
}

/// A file: a PDF with these lines of text.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilePlan {
    /// The short name of its project.
    pub project: String,
    /// The name of its folder, or none for the top of the project.
    pub folder: Option<String>,
    /// Its file name.
    pub name: String,
    /// The person who uploads it; none for the administrator.
    #[serde(default)]
    pub by: Option<String>,
    /// The lines of text of the PDF.
    pub lines: Vec<String>,
}

/// The page that names issues, saved again and again by two people.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionedPage {
    /// The short name of its project.
    pub project: String,
    /// The name of its folder.
    pub folder: String,
    /// Its name.
    pub name: String,
    /// The people who save it in turn, the first one makes it.
    pub writers: Vec<String>,
    /// Its lines: version n holds the first n. In the first, `{number}` stands for the Issue ID of
    /// the issue of the chain of part 9 with that number and `{hidden}` for that of the issue of part
    /// 9 the colleague may not see.
    pub lines: Vec<String>,
    /// The change note of each version.
    pub notes: Vec<String>,
}

/// A page made by a person in a folder.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedPage {
    /// The short name of its project.
    pub project: String,
    /// The name of its folder.
    pub folder: String,
    /// Its name.
    pub name: String,
    /// The person who makes it.
    pub by: String,
}

/// A folder restricted to one group, kept from the assistant.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestrictedFolder {
    /// The short name of its project.
    pub project: String,
    /// The name of the folder.
    pub folder: String,
    /// The name of the group, made by the administrator.
    pub group: String,
    /// The names of the people of the group.
    pub members: Vec<String>,
}

/// A file a person locked.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LockedFile {
    /// The file name, one of the files of the plan.
    pub file: String,
    /// The person who holds the lock.
    pub by: String,
}

/// A page that is made and deleted into the trash.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashedPage {
    /// The short name of its project.
    pub project: String,
    /// The name of its folder.
    pub folder: String,
    /// Its name.
    pub name: String,
    /// The person who makes it and deletes it.
    pub by: String,
    /// Its text.
    pub text: String,
}

/// The parts of the dump of the documents that the plan says exactly.
const PARTS: [&str; 8] = [
    "projects",
    "page",
    "ready_made",
    "restricted",
    "locked",
    "trash",
    "inside_only",
    "texts_read",
];

impl DocumentsPlan {
    /// The text of version `number` (from 1) of the page, with the Issue IDs of `keys` (by the
    /// placeholder they stand for, `{142}` or `{hidden}`) put in.
    #[must_use]
    pub fn page_text(&self, number: usize, keys: &BTreeMap<String, String>) -> String {
        let mut text = self
            .page
            .lines
            .iter()
            .take(number)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n\n");
        for (placeholder, key) in keys {
            text = text.replace(&format!("{{{placeholder}}}"), key);
        }
        text.push('\n');
        text
    }

    /// The counting numbers of the issues of the chain the first line of the page names.
    #[must_use]
    pub fn named_numbers(&self) -> Vec<u32> {
        let first = self.page.lines.first().map_or("", String::as_str);
        first
            .split('{')
            .skip(1)
            .filter_map(|part| part.split('}').next())
            .filter_map(|inside| inside.parse().ok())
            .collect()
    }

    /// The part `documents` of a dump that has what the plan says.
    #[must_use]
    pub fn made(&self) -> Value {
        let mut projects: BTreeMap<&str, [u64; 3]> = BTreeMap::new();
        for folder in &self.folders {
            projects.entry(&folder.project).or_default()[0] += 1;
        }
        let pages = self
            .pages
            .iter()
            .map(|page| page.project.as_str())
            .chain([self.page.project.as_str(), self.ready_made.project.as_str()]);
        for project in pages {
            projects.entry(project).or_default()[1] += 1;
        }
        for file in &self.files {
            projects.entry(&file.project).or_default()[2] += 1;
        }
        let projects: BTreeMap<&str, Value> = projects
            .into_iter()
            .map(|(project, [folders, pages, files])| {
                (
                    project,
                    json!({ "folders": folders, "pages": pages, "files": files }),
                )
            })
            .collect();
        let mut writers: Vec<&String> = self.page.writers.iter().collect();
        writers.sort();
        writers.dedup();
        let mut members = self.restricted.members.clone();
        members.sort();
        json!({
            "projects": projects,
            "page": {
                "name": self.page.name,
                "versions": self.page.lines.len(),
                "writers": writers,
                "notes": self.page.notes.len(),
                "links": self.named_numbers().len(),
            },
            "ready_made": { "name": self.ready_made.name, "text_of_the_ready_made_page": true },
            "restricted": {
                "folder": self.restricted.folder,
                "groups": [self.restricted.group],
                "members": members,
                "kept_from_ai": true,
            },
            "locked": [{ "file": self.locked.file, "by": self.locked.by }],
            "trash": [{ "project": self.trashed.project, "name": self.trashed.name }],
            "inside_only": [self.locked.file],
            "texts_read": self.files.len(),
        })
    }

    /// Judges the part `documents` of the dump.
    pub(crate) fn judge(&self, judge: &mut Judge<'_>, work: &Value) {
        let found = &work["documents"];
        let planned = self.made();
        for part in PARTS {
            if found[part] != planned[part] {
                judge.problem(&format!(
                    "the part {part} of the documents is {}, the plan has {}",
                    found[part], planned[part]
                ));
            }
        }
        if !self.files.iter().any(|file| file.name == self.locked.file) {
            judge.problem(&format!(
                "the locked file {} is not a file of the plan",
                self.locked.file
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;

    use crate::sample::Layout;
    use crate::sample_issues::tests::made;

    #[test]
    fn the_page_names_the_issues_of_its_first_line_and_grows_by_a_line_a_version() {
        let plan = Layout::bundled().unwrap().issues.work.documents;
        assert_eq!(plan.named_numbers(), [142, 147]);
        assert_eq!(plan.page.lines.len(), plan.page.notes.len());
        let keys = BTreeMap::from([
            ("142".to_owned(), "WEB-142".to_owned()),
            ("147".to_owned(), "WEB-147".to_owned()),
            ("hidden".to_owned(), "AND-7".to_owned()),
        ]);
        let first = plan.page_text(1, &keys);
        assert!(first.contains("WEB-142") && first.contains("WEB-147") && first.contains("AND-7"));
        assert!(!first.contains('{'));
        let all = plan.page_text(plan.page.lines.len(), &keys);
        assert_eq!(all.matches("\n\n").count(), plan.page.lines.len() - 1);
    }

    #[test]
    fn the_word_inside_one_file_stands_nowhere_else_in_the_plan() {
        let plan = Layout::bundled().unwrap().issues.work.documents;
        let inside = |text: &str| text.to_lowercase().contains(&plan.inside_only);
        let files: Vec<&str> = plan
            .files
            .iter()
            .filter(|file| file.lines.iter().any(|line| inside(line)))
            .map(|file| file.name.as_str())
            .collect();
        assert_eq!(files, [plan.locked.file.as_str()]);
        assert!(!plan.pages.iter().any(|page| inside(&page.text)));
        assert!(!plan.page.lines.iter().any(|line| inside(line)));
    }

    #[test]
    fn what_the_documents_of_the_plan_have_has_to_be_there() {
        let plan = Layout::bundled().unwrap().issues;
        let asked = plan.small_total;
        let ok = made(&plan, asked);
        assert_eq!(plan.problems(asked, "run", &ok), Vec::<String>::new());
        for part in super::PARTS {
            let mut dump = ok.clone();
            dump["issues"]["work"]["documents"][part] = json!(null);
            let problems = plan.problems(asked, "run", &dump);
            assert!(
                problems.iter().any(|problem| problem.contains(part)),
                "{part}: {problems:?}"
            );
        }
    }
}
