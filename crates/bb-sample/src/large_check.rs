//! The check of the large dataset (architecture §11, *Large dataset*): it reads the database back
//! and holds it against the rules of the sample that apply to the large dataset, and makes a fingerprint
//! that two runs with one seed must share.
//!
//! - **Counters:** each project that counts its issue IDs has a counter equal to the number of
//!   its issues, and every counting code is a number from 1 up to it.
//! - **Versions:** the version of an issue is one more than the number of its events that count a
//!   version up.
//! - **History:** every event about an issue has its row in the history of the issue.
//! - **What people are told:** a Guest is told only about issues they reported; neither a Guest
//!   nor a Contributor is told the value of *Cost center*. Every notification read is
//!   held against it; in a run of `--check` (every event makes its notifications) the rule also
//!   fails when it read none for a kind of person, so it cannot pass without looking.
//! - **Agent work (M7):** the agents have work in the shares the plan says, every piece of it has
//!   its hand-over, and the standing rules found issues in a dataset big enough for the search.
//! - **Releases (M10):** every issue planned for a release names one of the biggest project and
//!   stands in it or a sub-project, and in a family big enough some issues are planned for one and
//!   some found in one (`crate::large_views`).
//! - **Documents (DOC-01 to DOC-05):** the folders, pages and files hold what was made and the
//!   limits of a project and a folder, and their links, versions and texts are there
//!   (`crate::large_check_documents`).
//!
//! Every issue is read when there are few; with many, every n-th, so the check stays a matter of
//! minutes.

use std::collections::BTreeMap;
use std::hash::{Hash as _, Hasher as _};

use bb_app::access::StartingRole;
use bb_app::agent_work::{AgentWorkRecords as _, GrantStore as _};
use bb_app::agents::AgentStore as _;
use bb_app::comments::CommentStore as _;
use bb_app::history::HistoryStore as _;
use bb_app::notifications::NotificationStore as _;
use bb_app::tags::TagStore as _;
use bb_app::time::TimeStore as _;
use bb_app::time::spent::TimeSpentStore as _;
use bb_app::workflows::{StatusFilter, WorkflowStore as _};
use bb_core::event::{EntityRef, RecordKind};
use bb_core::fields::FieldKey;
use bb_core::history::HistoryKind;
use bb_core::id::{CommentId, FieldId, ProjectId, UserId};
use bb_core::notification::NotificationFilter;
use bb_core::readable_id::IdMode;

use crate::error::SampleError;
use crate::generate::Sample;

/// How many issues one read of the issues takes.
const PAGE: usize = 1000;
/// The most issues whose events and history are held against each other.
const SAMPLED_AT_MOST: usize = 20_000;
/// The most notifications of one person that are read.
const NOTIFICATIONS_AT_MOST: u64 = 200;
/// The most events and history rows read for one issue.
const ROWS_AT_MOST: u64 = 500;
/// The most agents and the most pieces of work of one agent that the check reads.
const AGENTS_AT_MOST: u64 = 100;
const WORK_AT_MOST: u64 = 1_000_000;
/// From how many issues on the search of the standing rules has to find some.
const RULES_NEED_ISSUES: usize = 100_000;
/// What a tag or a label with no name in the dataset counts as in the fingerprint, so that one the
/// check cannot name still changes it.
const UNKNOWN_NAME: &str = "<unknown>";

/// The name of a tag or a label for the fingerprint: its own, or [`UNKNOWN_NAME`].
fn name_or_marker(name: Option<&String>) -> String {
    name.map_or_else(|| UNKNOWN_NAME.to_owned(), Clone::clone)
}

/// What the check needs to know of the dataset that the database cannot say.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// The Guests and the Contributors, who may not be told of some things.
    pub(crate) guests: Vec<UserId>,
    pub(crate) contributors: Vec<UserId>,
    /// The own field *Cost center*.
    pub(crate) cost_center: Option<FieldId>,
    /// The documents that were made.
    pub(crate) documents: Option<crate::large_documents::Made>,
}

impl Facts {
    pub(crate) fn people(folk: &[crate::large_org::Folk]) -> (Vec<UserId>, Vec<UserId>) {
        let of = |role| {
            folk.iter()
                .filter(|each| each.role == role)
                .map(|each| each.id)
                .collect()
        };
        (of(StartingRole::Guest), of(StartingRole::Contributor))
    }
}

/// What the check found.
#[derive(Clone, Debug)]
pub struct Report {
    /// Every rule that does not hold, in a sentence.
    pub problems: Vec<String>,
    /// The same for two runs of one seed.
    pub fingerprint: u64,
    /// How many issues there are, and how many were held against their events.
    pub issues: usize,
    /// How many were held against their events.
    pub sampled: usize,
}

impl Sample {
    /// Holds the large dataset against the rules that apply to the large dataset; `check` is a run
    /// of `--check`, where the told-rules must have notifications to look at.
    ///
    /// # Errors
    /// [`SampleError`] when the database cannot be read.
    pub async fn check_large(&self, facts: &Facts, check: bool) -> Result<Report, SampleError> {
        let storage = &self.storage;
        let database = storage.database();
        let mut problems = Vec::new();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let issues = self.all_issues().await?;
        let mut counted: BTreeMap<ProjectId, (i64, i64)> = BTreeMap::new();
        for issue in &issues {
            (&issue.title, &issue.description, issue.status.as_str()).hash(&mut hasher);
            (issue.priority.code(), issue.code.as_str(), issue.version).hash(&mut hasher);
            (
                issue.created_at.as_microsecond(),
                issue.closed_at.map(jiff::Timestamp::as_microsecond),
            )
                .hash(&mut hasher);
            if issue.code.mode() == IdMode::Counting {
                let number: i64 = issue.code.as_str().parse().unwrap_or(0);
                let entry = counted.entry(issue.project).or_insert((0, 0));
                entry.0 += 1;
                entry.1 = entry.1.max(number);
            }
        }
        for (project, (count, highest)) in &counted {
            let stored = database.issue_counter(*project).await?.unwrap_or(0);
            if stored != *count || *highest != *count {
                problems.push(format!(
                    "the project {project} has {count} issues with counting IDs, the highest is {highest} and the counter says {stored}"
                ));
            }
        }
        // Tags and labels are hashed by name: their IDs come from the clock and the system, and
        // differ in every run.
        let tag_names: BTreeMap<_, _> = storage
            .tags()
            .await?
            .into_iter()
            .map(|tag| (tag.id, tag.name))
            .collect();
        let label_names: BTreeMap<_, _> = storage
            .labels()
            .await?
            .into_iter()
            .map(|label| (label.id, label.name))
            .collect();
        let step = issues.len().div_ceil(SAMPLED_AT_MOST).max(1);
        let mut sampled = 0;
        let mut booked = 0;
        for issue in issues.iter().step_by(step) {
            sampled += 1;
            self.check_history(issue, &mut problems).await?;
            self.hash_around(issue.id, (&tag_names, &label_names), &mut hasher)
                .await?;
            booked += self
                .check_time(issue.id, &mut hasher, &mut problems)
                .await?;
        }
        if check && booked == 0 {
            problems.push(
                "no sampled issue has a time entry, so the rules of time were not looked at"
                    .to_owned(),
            );
        }
        self.check_told(facts, &issues, check, &mut problems)
            .await?;
        self.check_agents(issues.len(), &mut hasher, &mut problems)
            .await?;
        let layout = bb_dev_words::sample::Layout::bundled()?;
        let biggest = layout
            .issues
            .projects
            .first()
            .map_or("", |project| project.short_name.as_str());
        self.check_releases(
            (&layout.large, biggest),
            &issues,
            &mut hasher,
            &mut problems,
        )
        .await?;
        self.check_documents(
            (facts.documents.as_ref(), biggest),
            &mut hasher,
            &mut problems,
        )
        .await?;
        Ok(Report {
            problems,
            fingerprint: hasher.finish(),
            issues: issues.len(),
            sampled,
        })
    }

    /// Every issue outside the trash, a page at a time.
    async fn all_issues(&self) -> Result<Vec<bb_core::issue::Issue>, SampleError> {
        let mut issues = Vec::new();
        let mut after = None;
        loop {
            let page = self
                .storage
                .live_issues_after(None, None, StatusFilter::Any, after, PAGE)
                .await?;
            after = page.last().map(|issue| issue.id);
            let done = page.len() < PAGE;
            issues.extend(page);
            if done {
                return Ok(issues);
            }
        }
    }

    /// Holds an issue against its events: its version counts the events that count one up, and
    /// every event has its row in the history of the issue.
    async fn check_history(
        &self,
        issue: &bb_core::issue::Issue,
        problems: &mut Vec<String>,
    ) -> Result<(), SampleError> {
        let (storage, database) = (&self.storage, self.storage.database());
        let about = EntityRef {
            kind: RecordKind::Issue.into(),
            id: issue.id.into(),
        };
        let events = database.events_about(&about, ROWS_AT_MOST).await?;
        let counted_up = events
            .iter()
            .filter(|event| event.counted_version())
            .count();
        if i64::try_from(counted_up).unwrap_or(-1) + 1 != issue.version {
            problems.push(format!(
                "the issue {} has the version {} but {counted_up} events that count a version up",
                issue.id, issue.version
            ));
        }
        let rows = storage
            .history_page(issue.id, None, None, 0, ROWS_AT_MOST)
            .await?;
        for event in &events {
            if rows.iter().all(|row| row.event != event.id) {
                problems.push(format!(
                    "the history of the issue {} has no row for the event {}",
                    issue.id, event.id
                ));
            }
        }
        Ok(())
    }

    /// Holds the time booked on a sampled issue against the one definition of time spent, and puts
    /// how many entries there are and their minutes into the fingerprint.
    async fn check_time(
        &self,
        issue: bb_core::id::IssueId,
        hasher: &mut impl std::hash::Hasher,
        problems: &mut Vec<String>,
    ) -> Result<usize, SampleError> {
        let storage = &self.storage;
        let entries = storage.entries_of_issue(issue, None, ROWS_AT_MOST).await?;
        let summed: u64 = entries
            .iter()
            .map(|entry| u64::from(entry.minutes.get()))
            .sum();
        let spent = storage.spent_on_issues(&[issue]).await?;
        let stored = spent
            .first()
            .map_or(0, |(_, minutes)| u64::from(minutes.get()));
        // An issue with more entries than one read holds is not summed whole.
        if entries.len() < usize::try_from(ROWS_AT_MOST).unwrap_or(usize::MAX) && summed != stored {
            problems.push(format!(
                "the issue {issue} has {summed} minutes in its time entries but time spent says {stored}"
            ));
        }
        (entries.len(), summed).hash(hasher);
        Ok(entries.len())
    }

    /// Puts what hangs on a sampled issue into the fingerprint: its comments (how many and their
    /// texts) and the tags and labels on it, which the columns of the issue do not show.
    async fn hash_around(
        &self,
        issue: bb_core::id::IssueId,
        (tag_names, label_names): (
            &BTreeMap<bb_core::id::TagId, String>,
            &BTreeMap<bb_core::id::LabelId, String>,
        ),
        hasher: &mut impl std::hash::Hasher,
    ) -> Result<(), SampleError> {
        let storage = &self.storage;
        let written = storage
            .history_page(issue, Some(HistoryKind::Comment), None, 0, ROWS_AT_MOST)
            .await?;
        let ids: Vec<CommentId> = written
            .iter()
            .filter_map(|row| CommentId::from_bytes(row.record.to_bytes()).ok())
            .collect();
        let mut texts: Vec<String> = storage
            .comments_by_ids(&ids)
            .await?
            .into_iter()
            .map(|comment| comment.text)
            .collect();
        texts.sort();
        (written.len(), texts).hash(hasher);
        let mut tags: Vec<_> = storage
            .issue_tags(issue)
            .await?
            .iter()
            .map(|each| name_or_marker(tag_names.get(&each.tag)))
            .collect();
        tags.sort();
        let mut labels: Vec<_> = storage
            .issue_labels(issue)
            .await?
            .iter()
            .map(|each| name_or_marker(label_names.get(&each.label)))
            .collect();
        labels.sort();
        (tags, labels).hash(hasher);
        Ok(())
    }

    /// The agent work: it is there, by state, and the standing rules found issues when the dataset
    /// is big enough for their search to find any. What is counted goes into the fingerprint.
    async fn check_agents(
        &self,
        issues: usize,
        hasher: &mut std::collections::hash_map::DefaultHasher,
        problems: &mut Vec<String>,
    ) -> Result<(), SampleError> {
        let storage = &self.storage;
        let mut by_state: BTreeMap<&'static str, u64> = BTreeMap::new();
        for agent in storage.all_agents(None, AGENTS_AT_MOST).await? {
            for work in storage.work_of_agent(agent.id, None, WORK_AT_MOST).await? {
                *by_state.entry(work.state.code()).or_default() += 1;
            }
        }
        by_state.hash(hasher);
        if by_state.is_empty() {
            problems.push("no agent has work, so the speed of agent work was not made".to_owned());
        }
        let mut matches = 0_u64;
        for rule in storage.open_rules().await? {
            matches += storage.matches_of(rule.id, None, WORK_AT_MOST).await?.len() as u64;
        }
        matches.hash(hasher);
        if matches == 0 && issues >= RULES_NEED_ISSUES {
            problems.push("the standing rules found no issue".to_owned());
        }
        Ok(())
    }

    async fn check_told(
        &self,
        facts: &Facts,
        issues: &[bb_core::issue::Issue],
        check: bool,
        problems: &mut Vec<String>,
    ) -> Result<(), SampleError> {
        let reporters: BTreeMap<_, _> = issues
            .iter()
            .map(|issue| (issue.id, issue.reported_by))
            .collect();
        let hidden = facts
            .cost_center
            .map(|field| FieldKey::Own(field).code().into_owned());
        let storage = &self.storage;
        for (people, only_own) in [(&facts.guests, true), (&facts.contributors, false)] {
            let mut read = 0_usize;
            for person in people {
                let told = storage
                    .notifications_of(
                        *person,
                        NotificationFilter::All,
                        None,
                        NOTIFICATIONS_AT_MOST,
                    )
                    .await?;
                read += told.len();
                for each in told {
                    let own = each
                        .issue
                        .is_none_or(|issue| reporters.get(&issue) == Some(person));
                    if only_own && !own {
                        problems.push(format!(
                            "a Guest was told of the issue {:?}, which they did not report",
                            each.issue
                        ));
                    }
                    if hidden
                        .as_ref()
                        .is_some_and(|key| each.changes.iter().any(|change| &change.field == key))
                    {
                        problems.push("a notification tells the value of Cost code to somebody who may not see it".to_owned());
                    }
                }
            }
            if check && !people.is_empty() && read == 0 {
                problems.push(format!(
                    "no notification of the {} was read, so the rules of what they are told were not checked",
                    if only_own { "Guests" } else { "Contributors" }
                ));
            }
        }
        Ok(())
    }
}
