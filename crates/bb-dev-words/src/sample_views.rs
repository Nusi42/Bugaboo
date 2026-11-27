//! Releases, boards and dashboards in the sample (M10 part 9, ISS-08, ISS-16, PLAN-06, PLAN-09,
//! CFG-03, CFG-05, QRY-07, PRJ-06): the plan of `issues.work.views` in `tools/dev/sample.json`, and
//! what TEST-SAMPLE-DATA holds the part `issues.work.views` of the dump against, judged by
//! [`ViewsPlan::judge`] as part of [`WorkPlan::judge`](crate::sample::WorkPlan).

use bb_core::issue::{IssueIcon, STARTING_ISSUE_TYPES};
use bb_core::message::{self, Message};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::sample_issues::Judge;

/// Releases, boards and dashboards (M10 part 9). Days are counted like those of the timeline, from
/// the first Monday after the end of the sample.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewsPlan {
    /// The short name of the project of the releases, the board, the calendar and the chain.
    pub project: String,
    /// The name of the person who makes the board, the calendar and the dashboard and pins them.
    pub person: String,
    /// The name of the colleague who gets the e-mailed search and has *No access* on a sub-project.
    pub colleague: String,
    /// The releases of the project.
    pub releases: Vec<ReleasePlan>,
    /// How many bugs of the project and its sub-projects were found in the released release and
    /// are planned for the planned one.
    pub bugs: u32,
    /// The board of the person.
    pub board: BoardPlan,
    /// The calendar of the person.
    pub calendar: SearchPlan,
    /// The blocking chain of the relation map.
    pub chain: ChainPlan,
    /// A loop of *blocks* in another project, kept as it was before loops were refused.
    pub r#loop: TitledIssues,
    /// The issue the colleague may not see, between two issues of his.
    pub hidden: TitledIssues,
    /// The dashboard of the person, made of ready-made boxes and shared with the project.
    pub dashboard: DashboardPlan,
    /// The search the colleague gets by e-mail.
    pub mail: MailPlan,
    /// The sub-project with a workflow of its own.
    pub sub_project: SubProjectWorkflow,
    /// The sub-project the colleague has *No access* on, where the hidden issue goes: read from
    /// `organization.noAccessOn` when the file is read, never written twice.
    #[serde(skip)]
    pub hidden_place: String,
}

/// A release of the project.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleasePlan {
    /// What it is called.
    pub name: String,
    /// Its *Release date*, in days from the first Monday after the end of the sample.
    pub day: i64,
    /// Whether it is marked *Released*; else it stays *Planned*.
    pub released: bool,
}

/// A saved search of the person.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchPlan {
    /// What it is called.
    pub name: String,
    /// The search text.
    pub text: String,
}

/// The board of the person: columns by status, rows by a field, a card limit on *In progress*.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoardPlan {
    /// What it is called.
    pub name: String,
    /// The search text.
    pub text: String,
    /// The search word of the field of the rows.
    pub rows: String,
    /// The card limit of the column *In progress*.
    pub card_limit: u32,
}

/// The blocking chain of the relation map (UX design §4.15).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainPlan {
    /// The issues, by their counting number in the project, each with its title.
    pub issues: Vec<ChainIssue>,
    /// The relations: the number it starts from, the forward name of the kind, the other number.
    pub relations: Vec<(u32, String, u32)>,
    /// The sub-issues: the number of the sub-issue and of its parent.
    pub parents: Vec<(u32, u32)>,
}

/// An issue of the chain.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChainIssue {
    /// Its counting number in the project.
    pub number: u32,
    /// Its title.
    pub title: String,
}

/// Issues the plan makes in a project, by their titles.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TitledIssues {
    /// The short name of the project.
    pub project: String,
    /// The titles, in the order the relations go.
    pub titles: Vec<String>,
    /// The start and due day of each issue, in days from the first Monday after the end of the
    /// sample; none when the issues have no dates.
    #[serde(default)]
    pub days: Vec<(i64, i64)>,
}

/// The dashboard of the person.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardPlan {
    /// What it is called.
    pub name: String,
    /// The words of its ready-made boxes, in order.
    pub boxes: Vec<String>,
}

/// The e-mailed search of the colleague.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailPlan {
    /// The name of the saved search.
    pub name: String,
    /// The search text.
    pub text: String,
    /// The weekdays it goes on, Monday first.
    pub days: [bool; 7],
    /// The whole hour of the day it goes at, in the colleague's time zone.
    pub hour: i64,
}

/// A sub-project with a workflow of its own for one issue type.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubProjectWorkflow {
    /// The short name of the sub-project.
    pub project: String,
    /// What the workflow is called.
    pub name: String,
    /// The name of the issue type it is for.
    pub issue_type: String,
}

/// The lists of relations in a part of the dump whose order says nothing: they are compared sorted.
const UNORDERED: [(&str, &str); 4] = [
    ("chain", "relations"),
    ("chain", "parents"),
    ("loop", "relations"),
    ("hidden", "relations"),
];

/// `views` with the lists of [`UNORDERED`] sorted.
fn canonical(views: &Value) -> Value {
    let mut views = views.clone();
    for (part, list) in UNORDERED {
        if let Some(items) = views[part][list].as_array_mut() {
            items.sort_by_key(ToString::to_string);
        }
    }
    views
}

/// The name of the starting type *Task*, which the issues the plan makes are.
fn task() -> String {
    STARTING_ISSUE_TYPES
        .iter()
        .find(|starting| starting.icon == IssueIcon::SquareCheck)
        .map(|starting| Message::from(starting.name).render())
        .unwrap_or_default()
}

impl ViewsPlan {
    /// The issues of the chain a sample with `in_project` issues in the project makes itself,
    /// because it has no issue of that number: the stand-ins, with the titles of the plan.
    #[must_use]
    pub fn stand_ins(&self, in_project: u64) -> u64 {
        self.chain
            .issues
            .iter()
            .filter(|issue| u64::from(issue.number) > in_project)
            .count() as u64
    }

    /// How many issues the plan makes in the place `short_name`, besides the issues of the plan of
    /// the sample: the stand-ins of the chain (for a place with `in_place` issues), the loop, the
    /// issues around the hidden one and the hidden one.
    pub(crate) fn made_in(&self, short_name: &str, in_place: u64) -> u64 {
        let mut made = 0;
        if short_name == self.project {
            made += self.stand_ins(in_place);
        }
        if short_name == self.r#loop.project {
            made += self.r#loop.titles.len() as u64;
        }
        if short_name == self.hidden.project {
            made += self.hidden.titles.len().saturating_sub(1) as u64;
        }
        if short_name == self.hidden_place {
            made += 1;
        }
        made
    }

    /// The issues the plan makes, all of the type *Task*, for a project with `in_project` issues.
    pub(crate) fn made_types(&self, in_project: u64) -> (String, u64) {
        let made = self.stand_ins(in_project)
            + self.r#loop.titles.len() as u64
            + self.hidden.titles.len() as u64;
        (task(), made)
    }

    /// How many relations the plan adds: the chain's, the loop's and the two around the hidden
    /// issue.
    pub(crate) fn made_relations(&self) -> u64 {
        (self.chain.relations.len()
            + self.r#loop.titles.len()
            + self.hidden.titles.len().saturating_sub(1)) as u64
    }

    /// The part `views` of a dump that has what the plan says, for a sample of `in_project`
    /// issues in the project.
    #[must_use]
    pub fn made(&self, in_project: u64) -> Value {
        let blocks = Message::from(message::RELATION_KIND_BLOCKS).render();
        let numbers = self.stand_ins(in_project) == 0;
        let title_of = |number: u32| {
            self.chain
                .issues
                .iter()
                .find(|issue| issue.number == number)
                .map(|issue| issue.title.clone())
                .unwrap_or_default()
        };
        let mut releases: Vec<Value> = self
            .releases
            .iter()
            .map(|release| {
                json!({
                    "name": release.name,
                    "state": if release.released { "released" } else { "planned" },
                    "release_day": release.day,
                    "released_on": release.released,
                })
            })
            .collect();
        releases.sort_by(|one, other| one["name"].as_str().cmp(&other["name"].as_str()));
        let chain_relations: Vec<Value> = self
            .chain
            .relations
            .iter()
            .map(|(from, kind, to)| json!([title_of(*from), kind, title_of(*to)]))
            .collect();
        let parents: Vec<Value> = self
            .chain
            .parents
            .iter()
            .map(|(child, parent)| json!([title_of(*child), title_of(*parent)]))
            .collect();
        let pairs = |titles: &[String]| {
            titles
                .windows(2)
                .map(|pair| json!([pair[0], blocks, pair[1]]))
                .collect::<Vec<_>>()
        };
        let mut loop_relations = pairs(&self.r#loop.titles);
        if let (Some(last), Some(first)) = (self.r#loop.titles.last(), self.r#loop.titles.first()) {
            loop_relations.push(json!([last, blocks, first]));
        }
        json!({
            "releases": releases,
            "found_in_and_planned_for": self.bugs,
            "board": {
                "name": self.board.name, "maker": self.person, "view": "board",
                "rows": self.board.rows, "card_limits": self.board.card_limit,
            },
            "calendar": { "name": self.calendar.name, "maker": self.person, "view": "calendar" },
            "chain": {
                "numbers_kept": numbers,
                "relations": chain_relations,
                "parents": parents,
            },
            "loop": {
                "relations": loop_relations,
                "blocks_loops": 1,
                "dated": self.r#loop.days.len(),
            },
            "hidden": {
                "relations": pairs(&self.hidden.titles),
                "kept_out": [self.colleague],
            },
            "dashboard": {
                "name": self.dashboard.name,
                "maker": self.person,
                "boxes": self.dashboard.boxes,
                "shared_with": [self.project],
            },
            "pins": [["saved-search", self.board.name], ["dashboard", self.dashboard.name]],
            "mails": [{
                "person": self.colleague,
                "search": self.mail.name,
                "days": self.mail.days,
                "hour": self.mail.hour,
            }],
        })
    }

    /// Judges the part `views` of the dump (and the projects of `work` that have a workflow of
    /// their own), for a sample of `in_project` issues in the project.
    pub(crate) fn judge(&self, judge: &mut Judge<'_>, work: &Value, in_project: u64) {
        let views = canonical(&work["views"]);
        let planned = canonical(&self.made(in_project));
        for part in [
            "releases",
            "found_in_and_planned_for",
            "board",
            "calendar",
            "chain",
            "loop",
            "hidden",
            "dashboard",
            "pins",
            "mails",
        ] {
            if views[part] != planned[part] {
                judge.problem(&format!(
                    "the part {part} of the releases, boards and dashboards is {}, the plan has {}",
                    views[part], planned[part]
                ));
            }
        }
        let own = work["own_workflow_projects"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        if !own
            .iter()
            .any(|project| project == self.sub_project.project.as_str())
        {
            judge.problem(&format!(
                "the sub-project {} does not use a workflow of its own",
                self.sub_project.project
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::sample::Layout;
    use crate::sample_issues::tests::made;

    #[test]
    fn a_small_sample_makes_stand_ins_and_the_full_one_keeps_the_numbers() {
        let plan = Layout::bundled().unwrap().issues;
        let views = &plan.work.views;
        assert_eq!(views.stand_ins(0), views.chain.issues.len() as u64);
        let highest = views.chain.issues.iter().map(|issue| issue.number).max();
        assert_eq!(views.stand_ins(u64::from(highest.unwrap())), 0);
        assert_eq!(
            views.hidden_place,
            Layout::bundled().unwrap().organization.no_access_on
        );
    }

    #[test]
    fn what_the_views_of_the_plan_have_has_to_be_there() {
        let plan = Layout::bundled().unwrap().issues;
        for asked in [plan.total, plan.small_total] {
            let ok = made(&plan, asked);
            assert_eq!(plan.problems(asked, "run", &ok), Vec::<String>::new());
            for (part, bad, word) in [
                ("releases", json!([]), "releases"),
                (
                    "found_in_and_planned_for",
                    json!(0),
                    "found_in_and_planned_for",
                ),
                ("board", json!({}), "board"),
                ("calendar", json!(null), "calendar"),
                ("chain", json!({}), "chain"),
                ("loop", json!({ "blocks_loops": 0 }), "loop"),
                ("hidden", json!({ "kept_out": [] }), "hidden"),
                ("dashboard", json!({}), "dashboard"),
                ("pins", json!([]), "pins"),
                ("mails", json!([]), "mails"),
            ] {
                let mut dump = ok.clone();
                dump["issues"]["work"]["views"][part] = bad;
                let problems = plan.problems(asked, "run", &dump);
                assert!(
                    problems.iter().any(|p| p.contains(word)),
                    "{part}: {problems:?}"
                );
            }
            let mut dump = ok.clone();
            dump["issues"]["work"]["own_workflow_projects"] =
                json!([plan.work.own_workflow.project]);
            assert!(
                plan.problems(asked, "run", &dump)
                    .iter()
                    .any(|p| p.contains(&plan.work.views.sub_project.project))
            );
        }
    }

    #[test]
    fn the_relations_of_a_chain_are_compared_in_any_order() {
        let plan = Layout::bundled().unwrap().issues;
        let asked = plan.small_total;
        let mut dump = made(&plan, asked);
        if let Some(items) = dump["issues"]["work"]["views"]["chain"]["relations"].as_array_mut() {
            items.reverse();
        }
        assert_eq!(plan.problems(asked, "run", &dump), Vec::<String>::new());
    }
}
