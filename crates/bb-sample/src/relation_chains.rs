//! The chains the relation map is shown on (M10 part 9, ISS-16): the blocking chain of UX design
//! §4.15 on the issues of *Website* with the numbers of the plan, with its sub-issues; a loop of
//! *blocks* kept from before loops were refused; and an issue a Team member may not see between
//! two of his, so his map shows no chain through it.
//!
//! All of it goes through the use cases the screens call, as the administrator, one change a
//! second of the sample's clock, except the one relation that closes the loop (see
//! [`Maker::keep_a_loop`]).

use std::collections::BTreeMap;

use bb_app::auth::AppError;
use bb_app::context::Clock as _;
use bb_app::issues::{ChangeIssue, IssueQuery, IssueView, change_issue, issue};
use bb_app::relations::{RelationStore as _, SetParent, set_parent};
use bb_core::ErrorCode;
use bb_core::event::RecordKind;
use bb_core::id::{IssueId, RelationId};
use bb_core::issue::IssueIcon;
use bb_core::relation::{Relation, STARTING_RELATION_KINDS};
use bb_dev_words::sample::{TitledIssues, ViewsPlan};
use bb_store::AuthStorage;
use serde_json::Value;

use crate::error::{SampleError, Step};
use crate::generate::ADMINISTRATOR;
use crate::issues::Maker;
use crate::issues_plan::starting_name;
use crate::issues_setup::json;
use crate::large_ids::{ordered, rng_for};
use crate::relations::kind_named;
use crate::releases::no_change;
use crate::timeline_work::{BLOCKS, day_of, first_monday_after};

/// The kind of random numbers the relation that closes the loop draws its IDs from.
const LOOP_IDS: u64 = 21;

/// The issues part 9 made that later parts name: the issues of the chain by their numbers, and the
/// issues the colleague may not see.
pub(crate) struct Chained {
    /// The issues of the blocking chain, by their counting number in the plan.
    pub(crate) chain: BTreeMap<u32, IssueId>,
    /// The issues of the place the colleague has *No access* on.
    pub(crate) hidden: Vec<IssueId>,
}

/// An issue as the administrator reads it: its ID and its version.
fn id_and_version(answer: &Value) -> Result<(IssueId, i64), SampleError> {
    let issue = &answer["issue"];
    let id = issue["id"]
        .as_str()
        .and_then(|text| text.parse().ok())
        .ok_or_else(|| SampleError::NotMade(issue.to_string()))?;
    Ok((id, issue["version"].as_i64().unwrap_or(1)))
}

impl Maker<'_, '_> {
    /// The issue with this readable ID or internal ID, with its version, if there is one.
    pub(crate) async fn found(
        &self,
        token: &str,
        wanted: &str,
    ) -> Result<Option<(IssueId, i64)>, SampleError> {
        let answer = issue(
            &self.world.services.ctx(self.world.request()),
            IssueQuery {
                session_token: token.to_owned(),
                issue: wanted.to_owned(),
            },
        )
        .await;
        match answer {
            Err(AppError::Refused(ErrorCode::NotFound)) => Ok(None),
            answer => id_and_version(&json(answer, Step::Change)?).map(Some),
        }
    }

    /// Changes an issue as `change` says, from no change of the issue at `version`.
    async fn change(
        &self,
        token: &str,
        (id, version): (IssueId, i64),
        change: impl FnOnce(ChangeIssue) -> ChangeIssue,
    ) -> Result<(), SampleError> {
        self.world.tick();
        json(
            change_issue::<_, IssueView>(
                &self.world.services.ctx(self.world.request()),
                change(no_change(token, id, version)),
            )
            .await,
            Step::Change,
        )
        .map(drop)
    }

    /// The issues of the chain by their numbers: the issue of the project with the number, given
    /// the title of the plan, or, in a sample too small to have it, a new issue with the title.
    async fn chain_issues(
        &self,
        token: &str,
        plan: &ViewsPlan,
    ) -> Result<BTreeMap<u32, IssueId>, SampleError> {
        let task = self.type_named(&starting_name(IssueIcon::SquareCheck))?;
        let mut found = BTreeMap::new();
        let mut missing = Vec::new();
        // Every number is looked for before a stand-in is made, so a stand-in never takes a number
        // that an issue of the plan already has.
        for planned in &plan.chain.issues {
            let readable = format!("{}-{}", plan.project, planned.number);
            match self.found(token, &readable).await? {
                Some(issue) => {
                    self.change(token, issue, |change| ChangeIssue {
                        title: Some(planned.title.clone()),
                        ..change
                    })
                    .await?;
                    found.insert(planned.number, issue.0);
                }
                None => missing.push(planned),
            }
        }
        for planned in missing {
            let made = self
                .create_one(
                    token,
                    &plan.project,
                    task,
                    (&planned.title, None, None),
                    None,
                )
                .await?;
            found.insert(planned.number, made.id);
        }
        Ok(found)
    }

    /// Relates two issues by the starting kind at `kind`, unless the relation is there already (in
    /// either order for a kind that reads the same from both ends): a relation of the plan of the
    /// sample may stand between two issues of the chain.
    async fn relate_once(
        &self,
        token: &str,
        (first, other): (IssueId, IssueId),
        kind: usize,
    ) -> Result<(), SampleError> {
        let id = *self
            .setup
            .kinds
            .get(kind)
            .ok_or_else(|| SampleError::NotMade(kind.to_string()))?;
        let symmetric = STARTING_RELATION_KINDS
            .get(kind)
            .is_some_and(|starting| starting.forward == starting.backward);
        let storage = self.world.storage;
        if storage.relation_between(id, first, other).await?.is_some()
            || symmetric && storage.relation_between(id, other, first).await?.is_some()
        {
            return Ok(());
        }
        self.relate_by_kind(token, first, other, kind).await
    }

    /// Part 9: the blocking chain of the relation map with its sub-issues, the loop of *blocks*
    /// and the issue the colleague may not see between two of his.
    pub(crate) async fn chain_the_issues(
        &mut self,
        plan: &ViewsPlan,
    ) -> Result<Chained, SampleError> {
        let token = self.world.session_of(ADMINISTRATOR).await?;
        let issues = self.chain_issues(&token, plan).await?;
        let number = |at: &u32| {
            issues
                .get(at)
                .copied()
                .ok_or_else(|| SampleError::NotMade(at.to_string()))
        };
        for (from, kind, to) in &plan.chain.relations {
            self.relate_once(&token, (number(from)?, number(to)?), kind_named(kind)?)
                .await?;
        }
        for (child, parent) in &plan.chain.parents {
            let (id, version) = self
                .found(&token, &number(child)?.to_string())
                .await?
                .ok_or_else(|| SampleError::NotMade(child.to_string()))?;
            self.world.tick();
            json(
                set_parent(
                    &self.world.services.ctx(self.world.request()),
                    SetParent {
                        session_token: token.clone(),
                        issue: id.to_string(),
                        version,
                        parent: Some(number(parent)?.to_string()),
                    },
                )
                .await,
                Step::Relation,
            )?;
        }
        self.keep_a_loop(&token, &plan.r#loop).await?;
        let hidden = self.hide_one_between(&token, plan).await?;
        Ok(Chained {
            chain: issues,
            hidden,
        })
    }

    /// Makes the issues of `titled` in its project, as the administrator, each with the start and
    /// due day of its place in `titled.days` when it has one, and assigned to the person at the
    /// place `assigned` when one is given.
    async fn titled_issues(
        &self,
        token: &str,
        titled: &TitledIssues,
        assigned: Option<usize>,
    ) -> Result<Vec<IssueId>, SampleError> {
        let task = self.type_named(&starting_name(IssueIcon::SquareCheck))?;
        let monday = first_monday_after(self.world.start)?;
        let mut made = Vec::new();
        for (at, title) in titled.titles.iter().enumerate() {
            let (start, due) = match titled.days.get(at) {
                Some(&(start, due)) => (Some(day_of(monday, start)?), Some(day_of(monday, due)?)),
                None => (None, None),
            };
            let issue = self
                .create_one(token, &titled.project, task, (title, start, due), None)
                .await?;
            if let Some(person) = assigned {
                let person = self.world.people[person].id;
                self.change(token, (issue.id, issue.version), |change| ChangeIssue {
                    assigned_to: Some(vec![person]),
                    ..change
                })
                .await?;
            }
            made.push(issue.id);
        }
        Ok(made)
    }

    /// A loop of *blocks* in another project: each issue blocks the next, and the last blocks the
    /// first. Since a dependency has a date effect the use cases refuse the relation that closes a
    /// loop (ADR-0043, decision 4), while migration 49 kept the loops stored before it; so that one
    /// relation is written the way the large dataset writes its rows, with its event, as it stands
    /// in a database that was upgraded.
    async fn keep_a_loop(&self, token: &str, titled: &TitledIssues) -> Result<(), SampleError> {
        let issues = self.titled_issues(token, titled, None).await?;
        for pair in issues.windows(2) {
            self.relate_by_kind(token, pair[0], pair[1], BLOCKS).await?;
        }
        let (Some(last), Some(first)) = (issues.last(), issues.first()) else {
            return Ok(());
        };
        let kind = *self
            .setup
            .kinds
            .get(BLOCKS)
            .ok_or_else(|| SampleError::NotMade(BLOCKS.to_string()))?;
        self.world.tick();
        let time = self.world.clock.now();
        let mut random = rng_for(self.world.seed, LOOP_IDS, 0);
        let administrator = self.world.people[ADMINISTRATOR].id;
        let relation = Relation {
            id: ordered(RelationId::from_parts, time, &mut random)?,
            kind,
            from: *last,
            to: *first,
            added_by: administrator,
            added_at: time,
        };
        let event = crate::large_build::event(
            &mut random,
            time,
            administrator,
            RecordKind::Relation,
            relation.id,
            bb_app::event_members::relation_added(&relation),
        )?;
        self.world
            .storage
            .database()
            .record_changes(&[event], async |transaction| {
                AuthStorage::insert_relation(transaction, &relation).await
            })
            .await?;
        Ok(())
    }

    /// Two issues of the colleague in the project of the plan, and one of the sub-project he has
    /// *No access* on between them: the first blocks it and it blocks the last, so his relation
    /// map of either shows no chain through it.
    async fn hide_one_between(
        &self,
        token: &str,
        plan: &ViewsPlan,
    ) -> Result<Vec<IssueId>, SampleError> {
        let colleague = self.person_named(&plan.colleague)?;
        let titles = &plan.hidden.titles;
        let (Some((first, rest)), Some(last)) = (titles.split_first(), titles.last()) else {
            return Ok(Vec::new());
        };
        let middle = rest.split_last().map_or(&[][..], |(_, middle)| middle);
        let place = |project: &str, titles: &[String]| TitledIssues {
            project: project.to_owned(),
            titles: titles.to_vec(),
            days: Vec::new(),
        };
        let mine = &plan.hidden.project;
        let mut chain = self
            .titled_issues(
                token,
                &place(mine, std::slice::from_ref(first)),
                Some(colleague),
            )
            .await?;
        let hidden = self
            .titled_issues(token, &place(&plan.hidden_place, middle), None)
            .await?;
        chain.extend(hidden.iter().copied());
        chain.extend(
            self.titled_issues(
                token,
                &place(mine, std::slice::from_ref(last)),
                Some(colleague),
            )
            .await?,
        );
        for pair in chain.windows(2) {
            self.relate_by_kind(token, pair[0], pair[1], BLOCKS).await?;
        }
        Ok(hidden)
    }
}
