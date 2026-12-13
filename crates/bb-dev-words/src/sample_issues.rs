//! What TEST-SAMPLE-DATA holds the issues of a made sample against: the plan of
//! `tools/dev/sample.json`, scaled to the number of issues the sample was asked to make. The
//! dump of the sample (`dump.json`, its part `issues`) says what was made; [`IssuePlan::problems`]
//! says in plain words what does not match. `xtask` (`cargo xtask dataset sample --check`) and the
//! tests of `bb-sample` both ask it, so the plan is judged in one place.

use bb_core::relation::STARTING_RELATION_KINDS;
use serde_json::Value;

use crate::sample::{IssuePlan, ProjectIssues, TypeShare};

/// `count` of the full sample scaled to a sample of `asked` issues out of `full`, rounded.
pub(crate) fn scaled(count: u32, full: u32, asked: u32) -> u64 {
    if full == 0 {
        return 0;
    }
    (u64::from(count) * u64::from(asked) + u64::from(full) / 2) / u64::from(full)
}

/// What is wrong, collected in plain words.
pub(crate) struct Judge<'a> {
    label: &'a str,
    percent: u32,
    problems: Vec<String>,
}

impl Judge<'_> {
    /// Something that is wrong in a way of its own.
    pub(crate) fn problem(&mut self, what: &str) {
        self.problems.push(format!(
            "{}: {what}. The sample has the work of architecture §11.",
            self.label
        ));
    }

    /// A made count has to be near the planned one: `percent` of it apart at most, and one.
    pub(crate) fn near(&mut self, what: &str, found: u64, planned: u64) {
        let allowed = (planned * u64::from(self.percent)).div_ceil(100).max(1);
        if found.abs_diff(planned) > allowed {
            self.problems.push(format!(
                "{}: {what} is {found}, the plan says {planned} (at most {allowed} apart). The sample has the issues of architecture §11.",
                self.label
            ));
        }
    }

    /// Something the plan has must be there at all.
    pub(crate) fn present(&mut self, what: &str, found: u64) {
        if found == 0 {
            self.problems.push(format!(
                "{}: the sample has no {what}. The plan of architecture §11 has them.",
                self.label
            ));
        }
    }

    /// Something the plan has exactly so many of.
    pub(crate) fn exactly(&mut self, what: &str, found: u64, planned: u64) {
        if found != planned {
            self.problems.push(format!(
                "{}: the sample has {found} {what}, the plan has {planned}.",
                self.label
            ));
        }
    }
}

impl IssuePlan {
    /// The shares of the types of a project: its own, or those of the whole sample.
    fn types_of<'a>(&'a self, project: &'a ProjectIssues) -> &'a [TypeShare] {
        project.types.as_deref().unwrap_or(&self.types)
    }

    /// How many issues the plan of the sample puts into the place `short_name`, for a sample of
    /// `asked` issues out of `full`; the issues the parts of the work make come on top.
    fn planned_in(&self, short_name: &str, asked: u32, full: u32) -> u64 {
        self.projects
            .iter()
            .flat_map(|project| {
                let planned = scaled(project.issues, full, asked);
                project
                    .places
                    .iter()
                    .map(move |place| (place, planned * u64::from(place.percent) / 100))
            })
            .find(|(place, _)| place.short_name == short_name)
            .map_or(0, |(_, planned)| planned)
    }

    /// The issues the parts of the work make in the place `short_name` that holds `in_place`
    /// issues of the plan: the goal of the timeline and its issues, and the issues of the
    /// releases, boards and dashboards.
    fn made_in(&self, short_name: &str, in_place: u64) -> u64 {
        let timeline = &self.work.timeline;
        let goal = if short_name == timeline.project {
            timeline.made_issues()
        } else {
            0
        };
        goal + self.work.views.made_in(short_name, in_place)
    }

    /// The issues the parts of the work make, by the name of their type.
    fn made_types(&self, asked: u32, full: u32) -> Vec<(String, u64)> {
        let views = &self.work.views;
        let mut made: Vec<(String, u64)> = self.work.timeline.made_types().into();
        made.push(views.made_types(self.planned_in(&views.project, asked, full)));
        made
    }

    /// The relations the parts of the work add: the dependencies of the timeline, and those of
    /// the releases, boards and dashboards.
    fn made_relations(&self) -> u64 {
        self.work.timeline.blocks.len() as u64 + self.work.views.made_relations()
    }

    /// What does not match the plan in the `issues` part of a dump, in plain words; empty when
    /// the sample has what the plan says, within `tolerancePercent`. `asked` is how many issues
    /// the sample was asked to make; `label` says which run the dump is of.
    #[must_use]
    pub fn problems(&self, asked: u32, label: &str, dump: &Value) -> Vec<String> {
        let mut judge = Judge {
            label,
            percent: self.tolerance_percent,
            problems: Vec::new(),
        };
        let issues = &dump["issues"];
        let number = |value: &Value| value.as_u64().unwrap_or(0);
        judge.exactly(
            "issues asked for",
            number(&issues["planned"]),
            u64::from(asked),
        );
        let full: u32 = self.projects.iter().map(|project| project.issues).sum();
        self.judge_projects(&mut judge, issues, asked, full);

        let relations = issues["relations"].as_object();
        let made: u64 = relations.map_or(0, |kinds| kinds.values().map(number).sum());
        judge.near(
            "the number of relations",
            made,
            scaled(self.relations, full, asked) + self.made_relations(),
        );
        judge.present(
            "relations of every kind",
            u64::from(relations.map_or(0, serde_json::Map::len) >= STARTING_RELATION_KINDS.len()),
        );
        judge.present(
            "chain of *blocks* deeper than four steps",
            u64::from(number(&issues["longest_blocks_chain"]) > 4),
        );
        judge.exactly(
            "circles of *causes* (the one deliberate circle)",
            number(&issues["causes_circles"]),
            1,
        );
        judge.present("sub-issues under goals", number(&issues["sub_issues"]));
        judge.present("tags on issues", number(&issues["tags_on_issues"]));
        judge.present("labels on issues", number(&issues["labels_on_issues"]));
        for field in &self.fields {
            judge.present(
                &format!("values of the own field {}", field.name),
                number(&issues["own_field_values"][field.name.as_str()]),
            );
        }
        judge.near(
            "the number of comments",
            number(&issues["comments"]),
            scaled(self.comments, full, asked).max(1),
        );
        judge.present("edited comments", number(&issues["edited_comments"]));
        judge.exactly("edit locks held", number(&issues["edit_locks"]), 1);
        judge.exactly("drafts waiting", number(&issues["drafts"]), 1);
        self.work.judge(&mut judge, &issues["work"], asked, full);
        let views = &self.work.views;
        views.judge(
            &mut judge,
            &issues["work"],
            self.planned_in(&views.project, asked, full),
        );
        self.work.documents.judge(&mut judge, &issues["work"]);
        judge.problems
    }

    /// The issues in each project and place, and of each type.
    fn judge_projects(&self, judge: &mut Judge<'_>, issues: &Value, asked: u32, full: u32) {
        let number = |value: &Value| value.as_u64().unwrap_or(0);
        let projects = issues["projects"].as_array().map_or(&[][..], Vec::as_slice);
        let total_of = |short_name: &str| {
            projects
                .iter()
                .find(|project| project["short_name"] == short_name)
                .map_or(0, |project| number(&project["total"]))
        };
        let per_project: Vec<u64> = self
            .projects
            .iter()
            .map(|project| {
                scaled(project.issues, full, asked)
                    + project
                        .places
                        .iter()
                        .map(|place| {
                            let in_place = self.planned_in(&place.short_name, asked, full);
                            self.made_in(&place.short_name, in_place)
                        })
                        .sum::<u64>()
            })
            .collect();
        let mut by_type = vec![0_u64; self.types.len()];
        for (project, planned) in self.projects.iter().zip(per_project) {
            let found: u64 = project
                .places
                .iter()
                .map(|place| total_of(&place.short_name))
                .sum();
            judge.near(
                &format!("the number of issues in {}", project.short_name),
                found,
                planned,
            );
            for place in &project.places {
                let in_place = self.planned_in(&place.short_name, asked, full);
                judge.near(
                    &format!("the number of issues in {}", place.short_name),
                    total_of(&place.short_name),
                    in_place + self.made_in(&place.short_name, in_place),
                );
            }
            let made: u64 = project
                .places
                .iter()
                .map(|place| {
                    let in_place = self.planned_in(&place.short_name, asked, full);
                    self.made_in(&place.short_name, in_place)
                })
                .sum();
            let planned = planned - made;
            for share in self.types_of(project) {
                if let Some(at) = self.types.iter().position(|known| known.name == share.name) {
                    by_type[at] += planned * u64::from(share.percent) / 100;
                }
            }
        }
        for (name, count) in self.made_types(asked, full) {
            if let Some(at) = self.types.iter().position(|known| known.name == name) {
                by_type[at] += count;
            }
        }
        for (share, planned) in self.types.iter().zip(by_type) {
            judge.near(
                &format!("the number of issues of the type {}", share.name),
                number(&issues["by_type"][share.name.as_str()]),
                planned,
            );
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use super::*;
    use crate::sample::{Layout, WorkPlan};

    /// A dump that has exactly what the plan says for `asked` issues.
    pub(crate) fn made(plan: &IssuePlan, asked: u32) -> Value {
        let full: u32 = plan.projects.iter().map(|project| project.issues).sum();
        let mut projects = Vec::new();
        let mut by_type = serde_json::Map::new();
        for project in &plan.projects {
            let planned = scaled(project.issues, full, asked);
            for place in &project.places {
                let in_place = planned * u64::from(place.percent) / 100;
                projects.push(json!({
                    "short_name": place.short_name,
                    "total": in_place + plan.made_in(&place.short_name, in_place),
                }));
            }
            for share in plan.types_of(project) {
                let entry = by_type.entry(share.name.clone()).or_insert(json!(0));
                *entry =
                    json!(entry.as_u64().unwrap_or(0) + planned * u64::from(share.percent) / 100);
            }
        }
        for (name, count) in plan.made_types(asked, full) {
            let entry = by_type.entry(name).or_insert(json!(0));
            *entry = json!(entry.as_u64().unwrap_or(0) + count);
        }
        let relations = scaled(plan.relations, full, asked) + plan.made_relations();
        json!({ "issues": {
            "planned": asked,
            "projects": projects,
            "by_type": by_type,
            "sub_issues": 40,
            "relations": {
                "blocks": relations / 2,
                "duplicate of": relations / 6,
                "causes": relations / 6,
                "related to": relations - relations / 2 - 2 * (relations / 6),
            },
            "longest_blocks_chain": 5,
            "causes_circles": 1,
            "tags_on_issues": 10,
            "labels_on_issues": 10,
            "own_field_values": { "Severity": 3, "Platforms": 3, "Customer": 3 },
            "comments": scaled(plan.comments, full, asked),
            "edited_comments": 5,
            "edit_locks": 1,
            "drafts": 1,
            "work": made_work(plan, asked, full),
        }})
    }

    /// The part `work` of a dump that has what the plan says.
    fn made_work(plan: &IssuePlan, asked: u32, full: u32) -> Value {
        let work = &plan.work;
        let counts = work.counts(asked, full);
        let pictures = counts.files * u64::from(work.files.pictures_percent) / 100;
        json!({
            "workflows": [
                { "name": "Simple", "statuses": 3, "changes": 6, "asks": 0 },
                { "name": "Bug", "statuses": 5, "changes": 10, "asks": 0 },
                { "name": "Development", "statuses": 6, "changes": 12, "asks": 0 },
                { "name": work.own_workflow.name, "statuses": 3, "changes": 6, "asks": 1 },
                { "name": work.views.sub_project.name, "statuses": 3, "changes": 6, "asks": 1 },
            ],
            "own_workflow_projects": [work.own_workflow.project, work.views.sub_project.project],
            "files": {
                "total": counts.files,
                "pictures": pictures,
                "pdfs": counts.files - pictures,
                "on_comments": counts.files / 5,
                "previews_ready": counts.files,
                "without_preview": 0,
            },
            "notifications": {
                "total": 100,
                "read": 40,
                "by_kind": { "assigned": 30, "followed-activity": 50 },
                "to": { "viewer": 30, "team_member": 70, "guest": 5 },
                "to_guests_about_others": 0,
            },
            "reports": {
                "contributor": counts.contributor_reports,
                "guest": counts.guest_reports,
            },
            "status_changes": { "team_member": counts.team_status_changes },
            "own_changes": { "contributor": counts.contributor_changes },
            "asked_for_who": 3,
            "follows": { "viewer": counts.viewer_follows },
            "time": made_time(work, asked, full),
            "ai": made_ai(&work.ai),
            "timeline": made_timeline(&work.timeline),
            "privacy": made_privacy(&work.privacy),
            "views": work.views.made(plan.planned_in(&work.views.project, asked, full)),
            "documents": work.documents.made(),
        })
    }

    /// The part `privacy` of a dump that has what the plan says.
    fn made_privacy(plan: &crate::sample::PrivacyPlan) -> Value {
        json!({
            "switched_off": 1,
            "removed": {
                "count": 1,
                "labelled": true,
                "name_held_until_a_day": true,
                "work_days": 1,
                "comments": 1,
            },
            "export": { "person": plan.export_of, "state": "ready" },
            "backups": plan.backups,
            "backups_recorded": plan.backups,
        })
    }

    /// The part `ai` of a dump that has what the plan says.
    fn made_ai(plan: &crate::sample::AiPlan) -> Value {
        let states = bb_core::agent_work::AgentWorkState::ALL
            .iter()
            .map(|state| (state.code().to_owned(), json!(2)))
            .collect::<serde_json::Map<_, _>>();
        let sorted = |names: &[String]| {
            let mut names = names.to_vec();
            names.sort();
            names
        };
        json!({
            "enabled": true,
            "agreement_confirmed": true,
            "projects_on": sorted(&plan.projects_on),
            "projects_off": sorted(&plan.projects_off),
            "never_sent_projects": sorted(&plan.never_sent_projects),
            "never_sent_fields": sorted(&plan.never_sent_fields),
            "never_sent_own_fields": sorted(&plan.never_sent_own_fields),
            "agents": plan.agents.iter().map(|name| json!({
                "name": name, "person": plan.person, "keys": 1, "state": "active",
            })).collect::<Vec<_>>(),
            "agents_with_a_role": 0,
            "agents_assigned": 0,
            "work": {
                "by_state": states,
                "waiting_with_question": 1,
                "waiting_with_plan": 1,
                "answered_questions": 1,
                "sent_back": 1,
                "accepted": 1,
                "thrown_away": 1,
                "results": 4,
                "on_issues_the_person_cannot_change": 0,
            },
            "rules": [{
                "search": plan.rule.search,
                "way": "propose",
                "days_ahead": plan.rule.days,
                "fields": [],
                "names_a_people_field": false,
                "matches": 3,
            }],
            "rules_never_run_out": false,
            "apps": 1,
            "marks": { "agent": 4, "matching_events": 4 },
        })
    }

    /// The part `timeline` of a dump that has what the plan says.
    fn made_timeline(plan: &crate::sample::TimelinePlan) -> Value {
        json!({
            "holidays": plan.holidays,
            "goal": { "title": plan.goal.title, "sub_issues": plan.issues.len() },
            "issues": plan.issues.iter().map(|issue| json!({
                "title": issue.title,
                "person": issue.person,
                "starts_before_due": plan.goal.due_day - issue.start_day,
                "ends_before_due": issue.due_day.map(|day| plan.goal.due_day - day),
                "estimate": issue.estimate,
            })).collect::<Vec<_>>(),
            "blocks": plan.blocks,
            "person": {
                "name": plan.person,
                "usual_days": plan.usual_days.iter()
                    .map(|works| json!([works, plan.usual_minutes]))
                    .collect::<Vec<_>>(),
                "share_percent": plan.share_percent,
                "away_times": 0,
            },
            "people_on_the_goal": 1 + plan.colleagues.len(),
            "own_estimates": [{ "issue": plan.own_estimate.issue, "set_by_the_person": true }],
        })
    }

    /// The part `time` of a dump that has what the plan says.
    fn made_time(work: &WorkPlan, asked: u32, full: u32) -> Value {
        let counts = work.time.counts(asked, full);
        json!({
            "work_days": 100,
            "entries": counts.entries,
            "entries_with_activity": counts.entries,
            "entries_with_cost_center": counts.entries,
            "changed_by_person": counts.changed_by_person,
            "changed_by_hr": counts.changed_by_hr,
            "running_timers": counts.running_timers,
            "estimated_issues": u64::from(work.time.estimated_percent) * u64::from(asked) / 100,
        })
    }

    #[test]
    fn the_judge_accepts_what_the_plan_says_for_every_size_of_sample() {
        let plan = Layout::bundled().unwrap().issues;
        for asked in [plan.total, plan.small_total, 200] {
            let dump = made(&plan, asked);
            assert_eq!(
                plan.problems(asked, "run", &dump),
                Vec::<String>::new(),
                "{asked}"
            );
        }
    }

    #[test]
    fn a_count_far_from_the_plan_is_named() {
        let plan = Layout::bundled().unwrap().issues;
        let asked = plan.small_total;
        let ok = made(&plan, asked);

        let mut dump = ok.clone();
        dump["issues"]["projects"][1]["total"] = json!(1);
        let problems = plan.problems(asked, "sqlite-1", &dump);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("sqlite-1") && p.contains("IOS")),
            "{problems:?}"
        );

        let mut dump = ok.clone();
        dump["issues"]["by_type"]["Bug"] = json!(5);
        assert!(
            plan.problems(asked, "run", &dump)
                .iter()
                .any(|p| p.contains("type Bug"))
        );

        let mut dump = ok.clone();
        dump["issues"]["comments"] = json!(3);
        assert!(
            plan.problems(asked, "run", &dump)
                .iter()
                .any(|p| p.contains("comments"))
        );

        // A count close to the plan, within the tolerance, passes.
        let mut dump = ok;
        let planned = dump["issues"]["comments"].as_u64().unwrap();
        dump["issues"]["comments"] = json!(planned + planned / 20);
        assert!(plan.problems(asked, "run", &dump).is_empty());
    }

    #[test]
    fn what_the_plan_has_has_to_be_there() {
        let plan = Layout::bundled().unwrap().issues;
        let asked = plan.small_total;
        let ok = made(&plan, asked);
        for (member, bad, word) in [
            ("longest_blocks_chain", json!(3), "chain"),
            ("causes_circles", json!(0), "circles"),
            ("causes_circles", json!(2), "circles"),
            ("sub_issues", json!(0), "sub-issues"),
            ("edited_comments", json!(0), "edited"),
            ("edit_locks", json!(0), "lock"),
            ("drafts", json!(2), "draft"),
            ("planned", json!(7), "asked"),
        ] {
            let mut dump = ok.clone();
            dump["issues"][member] = bad;
            let problems = plan.problems(asked, "run", &dump);
            assert!(
                problems.iter().any(|p| p.contains(word)),
                "{member}: {problems:?}"
            );
        }
        let mut dump = ok.clone();
        dump["issues"]["own_field_values"] = json!({ "Severity": 3 });
        assert!(
            plan.problems(asked, "run", &dump)
                .iter()
                .any(|p| p.contains("Platforms"))
        );
        let mut dump = ok;
        dump["issues"]["relations"] = json!({ "blocks": plan.relations });
        assert!(
            plan.problems(asked, "run", &dump)
                .iter()
                .any(|p| p.contains("every kind"))
        );
    }
}
