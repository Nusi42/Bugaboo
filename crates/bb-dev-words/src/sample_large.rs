//! The large dataset of PERF-01 (architecture §11, *Large dataset*): the numbers
//! `cargo xtask dataset large` makes the sample's kinds of things at, written in
//! `tools/dev/sample.json` under `large`. The shape (which kinds of things exist) is the sample's;
//! only the scale and the shares here are new.

use serde::Deserialize;

use crate::sample::LayoutError;

/// What the large dataset holds, and in what shares.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LargePlan {
    /// How many issues `cargo xtask dataset large` makes when no number is given.
    pub issues: u32,
    /// How many issues the runs of `cargo xtask dataset large --check` make.
    pub check_issues: u32,
    /// The folder the datasets are kept in, relative to the work folder (`/` as separator): one
    /// folder for each database.
    pub out: String,
    /// The folder of the runs of `--check`.
    pub check_out: String,
    /// Where the numbers of the benchmarks are kept.
    pub bench_out: String,
    /// Where the log of the nightly run is kept.
    pub nightly_out: String,
    /// The name of the PostgreSQL database that holds the large dataset.
    pub database: String,
    /// How many people there are in all: the sample's people and the rest.
    pub people: u32,
    /// How many projects there are in all: the sample's and the rest.
    pub projects: u32,
    /// How many sub-projects each project of the rest has at most (a project with its
    /// sub-projects is one family; the sample's four families keep theirs).
    pub sub_projects_each: u32,
    /// How many groups there are in all: the sample's and the rest.
    pub groups: u32,
    /// How many of the projects of the rest have a workflow of their own.
    pub own_workflow_projects: u32,
    /// How many months back the first issue was made.
    pub months: u32,
    /// How many comments there are on 100 issues.
    pub comments_per_100: u32,
    /// How many of 100 projects write in German (the rest in English); full-text search needs both.
    pub german_percent: u32,
    /// How many of 100 of the oldest issues are done, and how many of the newest; in between it
    /// goes in a line. An issue that is not done stands at a status on the way to done.
    pub done_percent_oldest: u32,
    /// See [`Self::done_percent_oldest`].
    pub done_percent_newest: u32,
    /// How many relations there are on 100 issues.
    pub relations_per_100: u32,
    /// How many of 100 issues are sub-issues of another one.
    pub sub_issue_percent: u32,
    /// How many of 100 issues carry tags.
    pub tag_percent: u32,
    /// How many of 100 issues carry a label.
    pub label_percent: u32,
    /// How many of 100 issues carry a file.
    pub file_percent: u32,
    /// How many of 100 issues are assigned to somebody.
    pub assigned_percent: u32,
    /// How many people at most follow an issue besides the one who reported it.
    pub followers_at_most: u32,
    /// How many of 100 events, the newest ones, the notifications are made for. Older events
    /// are marked as read by the notification reader without a notification, as a server that has
    /// been running for a long time has cleaned them up.
    pub notified_percent: u32,
    /// The same for the runs of `--check`: the
    /// rules of what Guests and Contributors are told need notifications to look at, and in a
    /// small dataset the newest 2 % hold none of theirs.
    pub check_notified_percent: u32,
    /// How many time entries there are on 100 issues (the people book on the issues they work
    /// on).
    pub time_entries_per_100: u32,
    /// How many weeks of working days are recorded for the people who work, counted back from the
    /// end of the dataset.
    pub work_weeks: u32,
    /// How many of 100 working days a person does not work (leave).
    pub leave_percent: u32,
    /// How many of 100 worked days are too long (a rule is broken).
    pub long_day_percent: u32,
    /// How many issues one transaction writes.
    pub batch: u32,
    /// How many of 100 issues are in the biggest tenth of the projects.
    pub big_projects_share: u32,
    /// How many of 100 issues of the biggest project (the first of the sample, with its
    /// sub-projects) have a start date, a due date and an estimate, for the timeline (M8, PERF-01).
    pub dated_percent: u32,
    /// The dates of those issues start within this many days after the end of the dataset.
    pub dated_days: u32,
    /// The most days one of those issues lasts (from its start date to its due date).
    pub dated_longest_days: u32,
    /// The releases of the biggest project and their share of its issues (M10, ISS-08, PERF-01:
    /// *releases of a project*, the board and the totals by release).
    pub releases: LargeReleases,
    /// How many of 100 issues of the biggest project (with its sub-projects) are related to the
    /// issue made before them in their project, so the relation map has chains to walk at three
    /// steps (M10, ISS-16, PERF-01: *relation map, three steps*).
    pub map_percent: u32,
    /// The agents and their work (M7 WP-13, PERF-01: *changes since*, the search of agent states and
    /// *My agents*).
    pub agents: LargeAgents,
    /// The folders, pages and files (DOC-01 to DOC-05, PERF-01: *a folder of a big project*,
    /// *a page with forty chips*, *the versions of a page*, *an issue with documents* and *search
    /// documents*).
    pub documents: LargeDocuments,
}

/// The releases of the biggest project of the large dataset, made by the use cases of releases.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LargeReleases {
    /// The names, in the order of their release dates: a month apart, the middle one at the end of
    /// the dataset. The ones before it are *Released*, and the first of them *Retired*.
    pub names: Vec<String>,
    /// How many of 100 issues of the biggest project are planned for one of them.
    pub planned_percent: u32,
    /// How many of 100 issues of the biggest project were found in one that was released.
    pub found_in_percent: u32,
}

/// The agent work of the large dataset: made by the use cases of agents, so the data is made by the
/// code that the benchmarks measure.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LargeAgents {
    /// How many agents the one person who works for them has.
    pub agents: u32,
    /// How many of 100 issues are handed over to an agent.
    pub work_percent: u32,
    /// How many issues each agent holds in an attempt that has not ended: half are being worked
    /// on, the rest wait for an answer to a question. An agent holds at most
    /// `DEFAULT_ISSUES_AT_ONCE` (5) of them, so this stays below it.
    pub open_per_agent: u32,
    /// Of the issues handed over, how many of 100 an agent ended with a result for the review.
    pub ready_percent: u32,
    /// How many standing rules there are, each over its own search in the biggest project.
    pub rules: u32,
    /// The search text of the standing rules: selective, so the match record is a few thousand.
    pub rule_search: String,
}

/// The documents of the large dataset, made by the use cases of documents after the agents. How
/// many there are follows the issues, so a small dataset has a few and the full one its tens of
/// thousands.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LargeDocuments {
    /// Pages per thousand issues.
    pub pages_per_1000: u32,
    /// Files per thousand issues: PDFs with a few lines of text, which the jobs read.
    pub files_per_1000: u32,
    /// How many projects hold documents: the biggest and the next ones by short name.
    pub projects: u32,
    /// How many of 100 documents are in the biggest project, at most the most a project holds
    /// (`DOCUMENTS_PER_PROJECT_MAX`).
    pub biggest_percent: u32,
    /// How many documents a folder holds; the first folder of the biggest project holds as many
    /// as a folder may (`FOLDER_CHILDREN_MAX`) when there are enough.
    pub per_folder: u32,
    /// How many issues of the biggest project one page names, each a chip.
    pub chip_issues: u32,
    /// How many versions one page of the biggest project has.
    pub versions: u32,
    /// How many of 100 pages of the biggest project name its first issue, so that issue has
    /// documents.
    pub naming_percent: u32,
    /// The name of the page at the top of the biggest project that names `chip_issues` issues.
    pub chips_page: String,
    /// The name of the page at the top of the biggest project with `versions` versions.
    pub versions_page: String,
    /// A word in many names and texts of the documents, for the benchmark of their search.
    pub search_word: String,
}

/// The folder every folder of the large dataset is inside of, relative to the work folder: the
/// datasets are thrown away and made again there, so nothing else may be named.
const WORK_FOLDER: &str = ".work";

/// Whether `folder` is a folder inside `.work/`: written with `/`, not empty, not absolute and
/// without `..` (`xtask` removes `<out>/<database>` before it makes a dataset).
fn inside_work_folder(folder: &str) -> bool {
    folder
        .strip_prefix(WORK_FOLDER)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(|rest| {
            !rest.is_empty()
                && !rest.contains(['\\', ':'])
                && rest.split('/').all(|part| !part.is_empty() && part != "..")
        })
}

impl LargePlan {
    /// What is wrong with the plan, in a sentence, if anything.
    pub(crate) fn check(&self) -> Result<(), LayoutError> {
        let folders = [
            ("out", &self.out),
            ("checkOut", &self.check_out),
            ("benchOut", &self.bench_out),
            ("nightlyOut", &self.nightly_out),
        ];
        if let Some((name, _)) = folders
            .iter()
            .find(|(_, folder)| !inside_work_folder(folder))
        {
            return Err(LayoutError::new(format!(
                "large.{name} must be a folder inside {WORK_FOLDER}/ (relative, with /, without ..)"
            )));
        }
        let percents = [
            ("germanPercent", self.german_percent),
            ("subIssuePercent", self.sub_issue_percent),
            ("tagPercent", self.tag_percent),
            ("labelPercent", self.label_percent),
            ("filePercent", self.file_percent),
            ("assignedPercent", self.assigned_percent),
            ("donePercentOldest", self.done_percent_oldest),
            ("donePercentNewest", self.done_percent_newest),
            ("notifiedPercent", self.notified_percent),
            ("checkNotifiedPercent", self.check_notified_percent),
            ("bigProjectsShare", self.big_projects_share),
            ("datedPercent", self.dated_percent),
            ("releases.plannedPercent", self.releases.planned_percent),
            ("releases.foundInPercent", self.releases.found_in_percent),
            ("mapPercent", self.map_percent),
            ("agents.workPercent", self.agents.work_percent),
            ("agents.readyPercent", self.agents.ready_percent),
            ("documents.biggestPercent", self.documents.biggest_percent),
            ("documents.namingPercent", self.documents.naming_percent),
        ];
        if let Some((name, _)) = percents.iter().find(|(_, value)| *value > 100) {
            return Err(LayoutError::new(format!(
                "large.{name} is a share of 100, not more"
            )));
        }
        let positive = [
            ("issues", self.issues),
            ("checkIssues", self.check_issues),
            ("people", self.people),
            ("projects", self.projects),
            ("months", self.months),
            ("batch", self.batch),
            ("datedDays", self.dated_days),
            ("datedLongestDays", self.dated_longest_days),
            ("agents.agents", self.agents.agents),
            ("releases.names", u32::from(!self.releases.names.is_empty())),
            ("documents.projects", self.documents.projects),
            ("documents.perFolder", self.documents.per_folder),
            ("documents.versions", self.documents.versions),
        ];
        if let Some((name, _)) = positive.iter().find(|(_, value)| *value == 0) {
            return Err(LayoutError::new(format!("large.{name} must be at least 1")));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::sample::Layout;

    #[test]
    fn the_bundled_large_plan_is_the_perf_scale() {
        let large = Layout::bundled().unwrap().large;
        assert_eq!(large.issues, 1_000_000);
        assert_eq!((large.people, large.projects), (500, 500));
    }

    #[test]
    fn a_share_over_a_hundred_or_a_count_of_zero_is_refused() {
        let text = include_str!("../../../tools/dev/sample.json");
        let broken = text.replace("\"germanPercent\": 30", "\"germanPercent\": 130");
        assert!(Layout::parse(&broken).is_err());
        let broken = text.replace("\"batch\": 2000", "\"batch\": 0");
        assert!(Layout::parse(&broken).is_err());
    }

    #[test]
    fn a_folder_of_the_large_dataset_must_be_inside_the_work_folder() {
        let text = include_str!("../../../tools/dev/sample.json");
        for name in ["out", "checkOut", "benchOut", "nightlyOut"] {
            let line = text
                .lines()
                .find(|line| {
                    line.trim_start()
                        .starts_with(&format!("\"{name}\": \".work/"))
                })
                .unwrap();
            for bad in [
                "",
                "target/x",
                "/x",
                "C:/x",
                ".work",
                ".work/",
                ".work/../x",
                ".work//x",
            ] {
                let broken = text.replace(line, &format!("    \"{name}\": \"{bad}\","));
                assert!(Layout::parse(&broken).is_err(), "{name} = {bad:?}");
            }
        }
    }
}
