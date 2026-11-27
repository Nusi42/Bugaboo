//! Releases in the sample (M10 part 9, ISS-08): the releases of the plan in *Website*, one marked
//! *Released* and one *Planned* with its *Release date*, and bugs of *Website* and its sub-projects
//! found in the released one and planned for the planned one. Made through the use cases the
//! screens call, as the administrator, one change a second of the sample's clock.

use std::collections::BTreeMap;

use bb_app::issues::{AskedBy, ChangeIssue, IssueView, change_issue};
use bb_app::releases::{ChangeRelease, CreateRelease, change_release, create_release};
use bb_core::given::SetTo;
use bb_core::id::{IssueId, ReleaseId};
use bb_core::issue::IssueIcon;
use bb_core::project_release::ReleaseState;
use bb_dev_words::sample::ViewsPlan;

use crate::error::{SampleError, Step};
use crate::generate::ADMINISTRATOR;
use crate::issues::Maker;
use crate::issues_plan::{kind_of, starting_name};
use crate::issues_setup::{id_in, json};
use crate::timeline_work::{day_of, first_monday_after};

/// A change of the issue at `version` that changes nothing yet: the one start of every change the
/// parts of the work make.
pub(crate) fn no_change(token: &str, issue: IssueId, version: i64) -> ChangeIssue {
    ChangeIssue {
        session_token: token.to_owned(),
        issue: issue.to_string(),
        version,
        issue_type: None,
        title: None,
        status: None,
        priority: None,
        start_date: None,
        due_date: None,
        estimated_time: None,
        time_left: None,
        assigned_to: None,
        found_in_release: None,
        planned_for_release: None,
        fields: BTreeMap::new(),
        asked_by: AskedBy::Person,
    }
}

impl Maker<'_, '_> {
    /// Part 9: the releases of the project and the bugs found in the released ones and planned for
    /// the first planned one.
    pub(crate) async fn create_releases(&mut self, plan: &ViewsPlan) -> Result<(), SampleError> {
        let token = self.world.session_of(ADMINISTRATOR).await?;
        let monday = first_monday_after(self.world.start)?;
        let ctx = self.world.services.ctx(self.world.request());
        let mut released = Vec::new();
        let mut planned = None;
        for release in &plan.releases {
            self.world.tick();
            let made = json(
                create_release(
                    &ctx,
                    CreateRelease {
                        session_token: token.clone(),
                        project: plan.project.clone(),
                        name: release.name.clone(),
                        release_date: Some(day_of(monday, release.day)?),
                    },
                )
                .await,
                Step::Change,
            )?;
            let id: ReleaseId = id_in(&made, "id")?;
            if !release.released {
                planned = planned.or(Some(id));
                continue;
            }
            self.world.tick();
            json(
                change_release(
                    &ctx,
                    ChangeRelease {
                        session_token: token.clone(),
                        project: plan.project.clone(),
                        release: id,
                        version: made["version"].as_i64().unwrap_or(1),
                        name: None,
                        release_date: None,
                        state: Some(ReleaseState::Released),
                        reason: None,
                    },
                )
                .await,
                Step::Change,
            )?;
            released.push(id);
        }
        let planned = planned.ok_or_else(|| SampleError::NotMade(plan.project.clone()))?;
        for bug in self.bugs_of(plan)? {
            let (id, version) = self
                .found(&token, &bug.to_string())
                .await?
                .ok_or_else(|| SampleError::NotMade(bug.to_string()))?;
            self.world.tick();
            json(
                change_issue::<_, IssueView>(
                    &ctx,
                    ChangeIssue {
                        found_in_release: Some(released.clone()),
                        planned_for_release: Some(SetTo::Value(planned)),
                        ..no_change(&token, id, version)
                    },
                )
                .await,
                Step::Change,
            )?;
        }
        Ok(())
    }

    /// The first bugs of the plan in the project and its sub-projects, as many as the plan says.
    fn bugs_of(&self, plan: &ViewsPlan) -> Result<Vec<IssueId>, SampleError> {
        let bug = kind_of(&self.names.types, &starting_name(IssueIcon::Bug))
            .ok_or_else(|| SampleError::NotMade(starting_name(IssueIcon::Bug)))?;
        let places: Vec<&str> = self
            .names
            .projects
            .iter()
            .filter(|project| project.short_name == plan.project)
            .flat_map(|project| project.places.iter().map(|place| place.short_name.as_str()))
            .collect();
        let bugs: Vec<IssueId> = self
            .plan
            .issues
            .iter()
            .zip(&self.issues)
            .filter(|(planned, _)| planned.kind == bug && places.contains(&planned.place.as_str()))
            .filter_map(|(_, made)| made.as_ref().map(|made| made.id))
            .take(plan.bugs as usize)
            .collect();
        if bugs.len() < plan.bugs as usize {
            return Err(SampleError::NotMade(starting_name(IssueIcon::Bug)));
        }
        Ok(bugs)
    }
}
