//! The part of the canonical dump that is about the releases, boards and dashboards (M10 part 9):
//! names, states, titles and days counted from the first Monday after the end of the sample, so
//! the dump does not change with the day the sample was made on; IDs are random by design.
//!
//! TEST-SAMPLE-DATA holds it against the plan in `tools/dev/sample.json`
//! (`bb_dev_words::sample::ViewsPlan`).

use std::collections::{BTreeMap, BTreeSet};

use bb_app::access::PolicyStore as _;
use bb_app::dashboards::DashboardStore as _;
use bb_app::pins::PinStore as _;
use bb_app::projects::ProjectStore as _;
use bb_app::relations::RelationStore as _;
use bb_app::releases::ReleaseStore as _;
use bb_app::saved_searches::SavedSearchStore as _;
use bb_app::search_mail::SearchMailStore as _;
use bb_core::dashboard::READY_MADE_BOXES;
use bb_core::id::{IssueId, ProjectId, RelationKindId, UserId};
use bb_core::issue::Issue;
use bb_core::message::{self, Message};
use bb_core::pin::PinTarget;
use bb_core::project::Project;
use bb_core::project_release::ReleaseState;
use bb_core::saved_search::{SavedSearch, ShareTarget};
use bb_dev_words::sample::{Layout, ViewsPlan};
use serde::Serialize;
use serde_json::{Value, json};

use crate::dump_issues::shape_of;
use crate::error::SampleError;
use crate::generate::Sample;
use crate::timeline_work::first_monday_after;

/// The kinds of relation: the forward name of each, and whether it reads the same from both ends.
type Kinds = BTreeMap<RelationKindId, (String, bool)>;

/// A relation as the dump names it: the title it starts from, the forward name of its kind and the
/// title of the other end.
type Named = (String, String, String);

/// More saved searches, dashboards or groups than a person of the sample has: read in one go.
const READ_AT_MOST: u64 = 1000;

/// A release of the project.
#[derive(Debug, Serialize)]
struct DumpRelease {
    name: String,
    state: String,
    /// Its *Release date*, in days from the first Monday after the end of the sample.
    release_day: Option<i64>,
    /// Whether the day it was marked *Released* is kept.
    released_on: bool,
}

/// The releases, boards and dashboards in the sample.
#[derive(Debug, Default, Serialize)]
pub(crate) struct DumpViews {
    releases: Vec<DumpRelease>,
    /// The issues found in every released release and planned for the planned one.
    found_in_and_planned_for: u64,
    board: Value,
    calendar: Value,
    chain: Value,
    r#loop: Value,
    hidden: Value,
    dashboard: Value,
    /// The pins of the person, in her order: their kind and the name of what they point to.
    pins: Vec<(String, String)>,
    mails: Vec<Value>,
}

/// The titles of the issues of `project` the plan names, with their issues.
fn titled<'a>(issues: &'a [Issue], project: ProjectId, titles: &[String]) -> Vec<&'a Issue> {
    titles
        .iter()
        .filter_map(|title| {
            issues
                .iter()
                .find(|issue| issue.project == project && issue.title == *title)
        })
        .collect()
}

impl Sample {
    /// Reads the releases, boards and dashboards from the store.
    pub(crate) async fn views_of(&self, issues: &[Issue]) -> Result<DumpViews, SampleError> {
        let plan = Layout::bundled()?.issues.work.views;
        let projects = self.storage.project_tree().await?;
        let id_of = |short_name: &str| {
            projects
                .iter()
                .find(|project| project.short_name.as_str() == short_name)
                .map(|project| project.id)
                .ok_or_else(|| SampleError::NotMade(short_name.to_owned()))
        };
        let project = id_of(&plan.project)?;
        let mut dump = DumpViews::default();
        self.releases_of(&mut dump, project, &projects, issues)
            .await?;
        let person = self.person_called(&plan.person)?;
        let made = self
            .storage
            .saved_searches_made_by(person, None, READ_AT_MOST)
            .await?;
        dump.board = Self::board_of(&plan, &made);
        dump.calendar = Self::search_of(&plan.calendar.name, &made, &plan.person);
        let kinds: Kinds = self
            .storage
            .relation_kinds()
            .await?
            .into_iter()
            .map(|kind| (kind.id, (kind.forward.clone(), kind.is_symmetric())))
            .collect();
        dump.chain = self.chain_of(&plan, issues, project, &kinds).await?;
        dump.r#loop = self
            .loop_of(&plan, issues, id_of(&plan.r#loop.project)?, &kinds)
            .await?;
        let hidden = (id_of(&plan.hidden.project)?, id_of(&plan.hidden_place)?);
        dump.hidden = self
            .hidden_of(&plan, issues, hidden, &kinds, &projects)
            .await?;
        dump.dashboard = self.dashboard_of(&plan, person, &projects).await?;
        dump.pins = self.pins_of(person).await?;
        dump.mails = self.mails_of(&plan).await?;
        Ok(dump)
    }

    /// The person of the sample called `name`.
    fn person_called(&self, name: &str) -> Result<UserId, SampleError> {
        self.people
            .iter()
            .find(|made| made.person.name == name)
            .map(|made| made.id)
            .ok_or_else(|| SampleError::NotMade(name.to_owned()))
    }

    /// The releases of the project, and the issues found in the released ones and planned for the
    /// planned one.
    async fn releases_of(
        &self,
        dump: &mut DumpViews,
        project: ProjectId,
        projects: &[Project],
        issues: &[Issue],
    ) -> Result<(), SampleError> {
        let monday = first_monday_after(self.options.start)?;
        let of_project = self.storage.releases_of_projects(vec![project]).await?;
        for release in &of_project {
            dump.releases.push(DumpRelease {
                name: release.name.clone(),
                state: release.state.code().to_owned(),
                release_day: release
                    .release_date
                    .map(|day| i64::from(monday.until(day).map_or(0, |span| span.get_days()))),
                released_on: release.released_on.is_some(),
            });
        }
        dump.releases
            .sort_by(|one, other| one.name.cmp(&other.name));
        let of_state = |state: ReleaseState| {
            of_project
                .iter()
                .filter(move |release| release.state == state)
                .map(|release| release.id)
        };
        let released: BTreeSet<_> = of_state(ReleaseState::Released).collect();
        let Some(planned) = of_state(ReleaseState::Planned).next() else {
            return Ok(());
        };
        let family: BTreeSet<ProjectId> = projects
            .iter()
            .filter(|each| each.id == project || each.parent == Some(project))
            .map(|each| each.id)
            .collect();
        let candidates: Vec<IssueId> = issues
            .iter()
            .filter(|issue| {
                family.contains(&issue.project) && issue.planned_for_release == Some(planned)
            })
            .map(|issue| issue.id)
            .collect();
        let mut found: BTreeMap<IssueId, BTreeSet<_>> = BTreeMap::new();
        for row in self.storage.found_in_of_issues(candidates.clone()).await? {
            found.entry(row.issue).or_default().insert(row.release);
        }
        dump.found_in_and_planned_for = candidates
            .iter()
            .filter(|issue| found.get(issue).is_some_and(|rows| *rows == released))
            .count() as u64;
        Ok(())
    }

    /// A saved search of the person by its name: its maker and the kind of view it is shown as.
    fn search_of(name: &str, made: &[SavedSearch], maker: &str) -> Value {
        made.iter().find(|search| search.name == name).map_or(
            Value::Null,
            |search| json!({ "name": search.name, "maker": maker, "view": search.view.code() }),
        )
    }

    /// The board of the person: as a saved search, with the field of its rows and the card limit
    /// of *In progress*.
    fn board_of(plan: &ViewsPlan, made: &[SavedSearch]) -> Value {
        let mut board = Self::search_of(&plan.board.name, made, &plan.person);
        let in_progress = Message::from(message::STATUS_IN_PROGRESS).render();
        if let Some(search) = made.iter().find(|search| search.name == plan.board.name) {
            board["rows"] = json!(search.board.rows);
            board["card_limits"] = json!(
                search
                    .board
                    .limits
                    .iter()
                    .find(|limit| limit.column.as_deref() == Some(in_progress.as_str()))
                    .map(|limit| limit.limit)
            );
        }
        board
    }

    /// The relations among `among`, each as the title it starts from, the forward name of its kind
    /// and the title of the other end: all of them, or only those of `planned` (a kind that reads
    /// the same from both ends in either order, written as the plan writes it).
    async fn relations_among(
        &self,
        among: &[&Issue],
        kinds: &Kinds,
        planned: Option<&BTreeSet<Named>>,
    ) -> Result<Vec<Named>, SampleError> {
        let title_of = |id: IssueId| {
            among
                .iter()
                .find(|issue| issue.id == id)
                .map(|issue| issue.title.clone())
        };
        let mut found = Vec::new();
        for issue in among {
            for relation in self.storage.relations_of(issue.id).await? {
                if relation.from != issue.id {
                    continue;
                }
                let (Some(from), Some(to)) = (title_of(relation.from), title_of(relation.to))
                else {
                    continue;
                };
                let (kind, symmetric) = kinds.get(&relation.kind).cloned().unwrap_or_default();
                let named = (from, kind, to);
                let Some(planned) = planned else {
                    found.push(named);
                    continue;
                };
                let turned = (named.2.clone(), named.1.clone(), named.0.clone());
                if planned.contains(&named) {
                    found.push(named);
                } else if symmetric && planned.contains(&turned) {
                    found.push(turned);
                }
            }
        }
        found.sort();
        Ok(found)
    }

    /// The blocking chain: the relations of the plan that are there and the sub-issues the plan
    /// names (the plan of the sample may relate two of its issues in another way as well), and
    /// whether every issue has the number of the plan.
    async fn chain_of(
        &self,
        plan: &ViewsPlan,
        issues: &[Issue],
        project: ProjectId,
        kinds: &Kinds,
    ) -> Result<Value, SampleError> {
        let chain = &plan.chain;
        let titles: Vec<String> = chain.issues.iter().map(|each| each.title.clone()).collect();
        let among = titled(issues, project, &titles);
        let title_of = |number: &u32| {
            chain
                .issues
                .iter()
                .find(|each| each.number == *number)
                .map(|each| each.title.clone())
                .unwrap_or_default()
        };
        let planned: BTreeSet<Named> = chain
            .relations
            .iter()
            .map(|(from, kind, to)| (title_of(from), kind.clone(), title_of(to)))
            .collect();
        let relations = self.relations_among(&among, kinds, Some(&planned)).await?;
        let mut parents = Vec::new();
        for (child, _) in &chain.parents {
            let Some(issue) = among.iter().find(|each| each.title == title_of(child)) else {
                continue;
            };
            if let Some(parent) = self.storage.parent_of(issue.id).await?
                && let Some(over) = among.iter().find(|each| each.id == parent.parent)
            {
                parents.push((issue.title.clone(), over.title.clone()));
            }
        }
        parents.sort();
        let numbers_kept = among.len() == chain.issues.len()
            && chain.issues.iter().all(|planned| {
                among.iter().any(|issue| {
                    issue.title == planned.title
                        && issue.code.as_str() == planned.number.to_string()
                })
            });
        Ok(json!({ "numbers_kept": numbers_kept, "relations": relations, "parents": parents }))
    }

    /// The loop of *blocks*: its relations, how many loops of *blocks* they make and how many of
    /// its issues have a start and a due date.
    async fn loop_of(
        &self,
        plan: &ViewsPlan,
        issues: &[Issue],
        project: ProjectId,
        kinds: &Kinds,
    ) -> Result<Value, SampleError> {
        let among = titled(issues, project, &plan.r#loop.titles);
        let relations = self.relations_among(&among, kinds, None).await?;
        let blocks = Message::from(message::RELATION_KIND_BLOCKS).render();
        let id_of = |title: &str| {
            among
                .iter()
                .find(|issue| issue.title == title)
                .map(|issue| issue.id)
        };
        let mut edges: BTreeMap<IssueId, Vec<IssueId>> = BTreeMap::new();
        for (from, kind, to) in &relations {
            if *kind == blocks
                && let (Some(from), Some(to)) = (id_of(from), id_of(to))
            {
                edges.entry(from).or_default().push(to);
            }
        }
        let dated = among
            .iter()
            .filter(|issue| issue.start_date.is_some() && issue.due_date.is_some())
            .count();
        Ok(json!({
            "relations": relations,
            "blocks_loops": shape_of(&edges).1,
            "dated": dated,
        }))
    }

    /// The issue the colleague may not see between two of his: the relations among the three, and
    /// the people who have *No access* on the project of the one in the middle or above it.
    async fn hidden_of(
        &self,
        plan: &ViewsPlan,
        issues: &[Issue],
        (mine, hidden): (ProjectId, ProjectId),
        kinds: &Kinds,
        projects: &[Project],
    ) -> Result<Value, SampleError> {
        let titles = &plan.hidden.titles;
        let middle = titles.len() / 2;
        let mut among = Vec::new();
        for (at, title) in titles.iter().enumerate() {
            let project = if at == middle { hidden } else { mine };
            among.extend(titled(issues, project, std::slice::from_ref(title)));
        }
        let relations = self.relations_among(&among, kinds, None).await?;
        let mut above = vec![hidden];
        while let Some(parent) = above
            .last()
            .and_then(|at| projects.iter().find(|each| each.id == *at))
            .and_then(|each| each.parent)
        {
            above.push(parent);
        }
        let mut kept_out = Vec::new();
        for project in above {
            for row in self.storage.assignments_on(Some(project)).await? {
                if let (None, Some(person)) = (row.role, row.person)
                    && let Some(made) = self.people.iter().find(|made| made.id == person)
                {
                    kept_out.push(made.person.name.clone());
                }
            }
        }
        kept_out.sort();
        Ok(json!({ "relations": relations, "kept_out": kept_out }))
    }

    /// The dashboard of the person: its ready-made boxes by their words, and whom it is shared
    /// with.
    async fn dashboard_of(
        &self,
        plan: &ViewsPlan,
        person: UserId,
        projects: &[Project],
    ) -> Result<Value, SampleError> {
        let dashboards = self
            .storage
            .dashboards_made_by(person, None, READ_AT_MOST)
            .await?;
        let Some(dashboard) = dashboards
            .iter()
            .find(|dashboard| dashboard.name == plan.dashboard.name)
        else {
            return Ok(Value::Null);
        };
        let mut boxes = self.storage.dashboard_boxes(dashboard.id).await?;
        boxes.sort_by_key(|each| each.position);
        let words: Vec<&str> = boxes
            .iter()
            .filter_map(|each| {
                READY_MADE_BOXES
                    .iter()
                    .find(|ready| Message::from(ready.which.title()).render() == each.spec.title)
                    .map(|ready| ready.which.code())
            })
            .collect();
        let groups = self.storage.groups().await?;
        let shared_with: Vec<String> = self
            .storage
            .dashboard_shares(dashboard.id)
            .await?
            .into_iter()
            .filter_map(|share| match share.target {
                ShareTarget::Project(id) => projects
                    .iter()
                    .find(|each| each.id == id)
                    .map(|each| each.short_name.as_str().to_owned()),
                ShareTarget::Group(id) => groups
                    .iter()
                    .find(|each| each.id == id)
                    .map(|each| each.name.clone()),
            })
            .collect();
        let maker = self.people.iter().find(|made| made.id == person);
        Ok(json!({
            "name": dashboard.name,
            "maker": maker.map(|made| made.person.name.clone()),
            "boxes": words,
            "shared_with": shared_with,
        }))
    }

    /// The pins of the person, in her order.
    async fn pins_of(&self, person: UserId) -> Result<Vec<(String, String)>, SampleError> {
        let mut pins = self.storage.pins_of(person).await?;
        pins.sort_by_key(|pin| pin.place);
        let mut named = Vec::new();
        for pin in pins {
            let name = match PinTarget::of(pin.kind, pin.target) {
                Some(PinTarget::SavedSearch(id)) => self
                    .storage
                    .saved_search(id)
                    .await?
                    .map(|search| search.name),
                Some(PinTarget::Dashboard(id)) => self
                    .storage
                    .dashboard(id)
                    .await?
                    .map(|dashboard| dashboard.name),
                Some(PinTarget::Project(id)) => self
                    .storage
                    .project(id)
                    .await?
                    .map(|project| project.short_name.as_str().to_owned()),
                // The sample pins no document.
                Some(PinTarget::Page(_) | PinTarget::File(_) | PinTarget::Folder(_)) | None => None,
            };
            named.push((pin.kind.code().to_owned(), name.unwrap_or_default()));
        }
        Ok(named)
    }

    /// The e-mailed searches of the colleague.
    async fn mails_of(&self, plan: &ViewsPlan) -> Result<Vec<Value>, SampleError> {
        let colleague = self.person_called(&plan.colleague)?;
        let mut mails = Vec::new();
        for mail in self.storage.search_mails_of(colleague).await? {
            let search = self
                .storage
                .saved_search(mail.search)
                .await?
                .map(|search| search.name);
            mails.push(json!({
                "person": plan.colleague,
                "search": search,
                "days": mail.days.days(),
                "hour": mail.hour.get(),
            }));
        }
        Ok(mails)
    }
}
