//! The share of releases, boards and dashboards in the large dataset (M10, PERF-01): the releases of
//! the biggest project, made by the use cases of releases, with *Found in release* and *Planned for
//! release* on a share of the issues of the project and its sub-projects; and a relation from a share
//! of those issues to the issue made before them in their project, so the relation map has chains
//! to walk at three steps. Each draws from a stream of its own (seed and number of the issue), so
//! it changes nothing else about the dataset.

use std::collections::{BTreeSet, VecDeque};
use std::hash::{Hash as _, Hasher};

use bb_app::projects::ProjectStore as _;
use bb_app::releases::{
    ChangeRelease, CreateRelease, ReleaseStore as _, change_release, create_release,
};
use bb_core::event::{DomainEvent, FieldChange, RecordKind};
use bb_core::id::{IssueId, ProjectId, RelationId, ReleaseId, UserId};
use bb_core::issue::Issue;
use bb_core::message;
use bb_core::project_release::{IssueFoundIn, Release, ReleaseState, found_in_rows};
use bb_core::relation::Relation;
use bb_dev_words::LargePlan;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp};

use crate::error::{SampleError, Step};
use crate::generate::{Sample, World};
use crate::issues_setup::json;
use crate::large_ids::{ordered, rng_for};
use crate::large_state::Bank;
use crate::relations::place_of;

/// The kind of random numbers the releases of an issue draw.
const RELEASES: u64 = 15;
/// The kind of random numbers the relation for the map draws, and its IDs.
const MAP: u64 = 16;
/// The days between two releases.
const DAYS_APART: i64 = 30;
/// How many issues the rule of the releases reads the rows of *Found in release* of at once.
const FOUND_IN_PAGE: usize = 1000;
/// From how many issues of the biggest project on some must be planned for a release and some
/// found in one: a smaller family can draw none.
const FAMILY_FOR_SHARES: usize = 100;

/// The releases of the plan that are marked *Released* once the issues are written: the ones
/// before the middle one, whose release dates are before the end of the dataset.
fn released_count(plan: &LargePlan) -> usize {
    plan.releases.names.len() / 2
}

/// Creates the releases of the biggest project, as the administrator whose session is `token`, a
/// month apart, the middle one on the last day of the dataset (`end`, in seconds since 1970).
/// Answers them as stored, in the order of their release dates. They are *Planned* until
/// [`mark_releases`] marks them, after the issues: the day a release is marked is its *Released
/// on*, and the clock of the dataset reaches the end only then.
pub(crate) async fn create_releases(
    world: &World<'_>,
    token: &str,
    plan: &LargePlan,
    project: &str,
    end: i64,
) -> Result<Vec<Release>, SampleError> {
    let ctx = world.services.ctx(world.request());
    let last_day = Timestamp::from_second(end)
        .map_err(|error| SampleError::step(Step::Dataset, &error))?
        .to_zoned(TimeZone::UTC)
        .date();
    let middle = i64::try_from(released_count(plan)).unwrap_or(0);
    for (at, name) in (0_i64..).zip(&plan.releases.names) {
        let day = last_day
            .checked_add(Span::new().days((at - middle) * DAYS_APART))
            .map_err(|error| SampleError::step(Step::Dataset, &error))?;
        world.tick();
        json(
            create_release(
                &ctx,
                CreateRelease {
                    session_token: token.to_owned(),
                    project: project.to_owned(),
                    name: name.clone(),
                    release_date: Some(day),
                },
            )
            .await,
            Step::Dataset,
        )?;
    }
    let id = world.project_named(project).await?;
    let mut releases = world.storage.releases_of_projects(vec![id]).await?;
    releases.sort_by_key(|release| release.release_date);
    Ok(releases)
}

/// Marks the releases before the middle one *Released*, and the first of them then *Retired*, as
/// the administrator, who signs in again (writing the issues moved the clock past the end of the
/// first session).
pub(crate) async fn mark_releases(
    world: &World<'_>,
    plan: &LargePlan,
    project: &str,
    releases: &[Release],
) -> Result<(), SampleError> {
    let token = world.session_of(world.administrator()?).await?;
    let ctx = world.services.ctx(world.request());
    for (at, release) in releases.iter().take(released_count(plan)).enumerate() {
        let states = if at == 0 {
            &[ReleaseState::Released, ReleaseState::Retired][..]
        } else {
            &[ReleaseState::Released][..]
        };
        let mut version = release.version;
        for state in states {
            world.tick();
            let changed = json(
                change_release(
                    &ctx,
                    ChangeRelease {
                        session_token: token.clone(),
                        project: project.to_owned(),
                        release: release.id,
                        version,
                        name: None,
                        release_date: None,
                        state: Some(*state),
                        reason: None,
                    },
                )
                .await,
                Step::Dataset,
            )?;
            version = changed["version"].as_i64().unwrap_or(version + 1);
        }
    }
    Ok(())
}

/// What issue number `index` in the place `place_at` names of the releases of the biggest project:
/// the rows of *Found in release* and the members of its new event. It is planned for one of them
/// (`issue` gets it) and found in one that was released, each on its share of the issues of that
/// project and its sub-projects.
pub(crate) fn releases_of(
    bank: &Bank,
    seed: u64,
    (index, place_at): (u32, usize),
    issue: &mut Issue,
) -> (Vec<IssueFoundIn>, Vec<FieldChange>) {
    let all = &bank.releases;
    if all.is_empty() || !bank.in_biggest_family(place_at) {
        return (Vec::new(), Vec::new());
    }
    let shares = &bank.plan.releases;
    let mut random = rng_for(seed, RELEASES, u64::from(index));
    if random.chance(shares.planned_percent) {
        issue.planned_for_release = Some(all[random.below(all.len())].id);
    }
    let released: Vec<ReleaseId> = all
        .iter()
        .take(released_count(&bank.plan))
        .map(|release| release.id)
        .collect();
    let found: Vec<ReleaseId> = if !released.is_empty() && random.chance(shares.found_in_percent) {
        vec![released[random.below(released.len())]]
    } else {
        Vec::new()
    };
    let members = bb_app::event_members::releases_of_new_issue(issue, &found, all);
    (found_in_rows(issue.id, &found), members)
}

/// The relation for the relation map of issue number `index` in the place `place_at`, made at
/// `time` by `reporter`, with its event put into `events`: *related to* the issue made before it
/// in its place, on the share of the issues of the biggest project, unless its random relation
/// (`random`) is that one already.
pub(crate) fn map_relation(
    bank: &Bank,
    seed: u64,
    (index, place_at): (u32, usize),
    (issue, reporter, time): (IssueId, UserId, Timestamp),
    (recent, random): (&VecDeque<IssueId>, Option<&Relation>),
    events: &mut Vec<DomainEvent>,
) -> Result<Option<Relation>, SampleError> {
    let Some(before) = recent.back().copied() else {
        return Ok(None);
    };
    let Some(kind) = bank
        .kinds
        .get(place_of(message::RELATION_KIND_RELATED_TO))
        .copied()
    else {
        return Ok(None);
    };
    let mut draws = rng_for(seed, MAP, u64::from(index));
    let taken = random.is_some_and(|each| each.to == before && each.kind == kind);
    if taken || !bank.in_biggest_family(place_at) || !draws.chance(bank.plan.map_percent) {
        return Ok(None);
    }
    let relation = Relation {
        id: ordered(RelationId::from_parts, time, &mut draws)?,
        kind,
        from: issue,
        to: before,
        added_by: reporter,
        added_at: time,
    };
    events.push(crate::large_build::event(
        &mut draws,
        time,
        reporter,
        RecordKind::Relation,
        relation.id,
        bb_app::event_members::relation_added(&relation),
    )?);
    Ok(Some(relation))
}

impl Sample {
    /// The rule of the releases of the large dataset (M10): every issue planned for a release names
    /// one of the biggest project and stands in its family, and in a family big enough some are
    /// planned for one and some found in one. Puts how many issues name one into the fingerprint.
    pub(crate) async fn check_releases(
        &self,
        (plan, biggest): (&LargePlan, &str),
        issues: &[Issue],
        hasher: &mut impl Hasher,
        problems: &mut Vec<String>,
    ) -> Result<(), SampleError> {
        let storage = &self.storage;
        let projects = storage.project_tree().await?;
        let Some(biggest) = projects
            .iter()
            .find(|project| project.short_name.as_str() == biggest)
        else {
            return Ok(());
        };
        let family: BTreeSet<ProjectId> = projects
            .iter()
            .filter(|project| project.id == biggest.id || project.parent == Some(biggest.id))
            .map(|project| project.id)
            .collect();
        let releases: BTreeSet<ReleaseId> = storage
            .releases_of_projects(vec![biggest.id])
            .await?
            .into_iter()
            .map(|release| release.id)
            .collect();
        let in_family: Vec<&Issue> = issues
            .iter()
            .filter(|issue| family.contains(&issue.project))
            .collect();
        let mut planned = 0_usize;
        for issue in issues {
            let Some(release) = issue.planned_for_release else {
                continue;
            };
            planned += 1;
            if !releases.contains(&release) || !family.contains(&issue.project) {
                problems.push(format!(
                    "the issue {} is planned for the release {release}, which is not one of the biggest project and its sub-projects",
                    issue.id
                ));
            }
        }
        let mut found = 0_usize;
        for page in in_family.chunks(FOUND_IN_PAGE) {
            let ids = page.iter().map(|issue| issue.id).collect();
            found += storage.found_in_of_issues(ids).await?.len();
        }
        if in_family.len() >= FAMILY_FOR_SHARES
            && (planned == 0 && plan.releases.planned_percent > 0
                || found == 0 && plan.releases.found_in_percent > 0)
        {
            problems.push(format!(
                "of {} issues of the biggest project and its sub-projects, {planned} are planned for a release and {found} found in one",
                in_family.len()
            ));
        }
        (releases.len(), planned, found).hash(hasher);
        Ok(())
    }
}
