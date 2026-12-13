//! The large dataset (architecture §11, *Large dataset*, PERF-01): the sample's kinds of things at
//! the scale the budgets are measured on, written in big transactions.
//!
//! The first start, the fifty people, the organization and what the issues stand on (issue types,
//! own fields, labels, the workflow of Operations) are made by the same use cases as the sample.
//! The rest, hundreds of people and projects and every issue with its events, comments, tags and
//! files, is written in big transactions by [`crate::large_org`] and [`crate::large_write`], and the
//! history and the notifications are then read from the events by the code a server runs. The
//! documents follow, made by the use cases of documents ([`crate::large_documents`]); a dataset
//! made before them gets them by [`crate::add_to`].

use bb_app::context::Clock as _;
use bb_app::settings::{ChangeSetting, SettingsScope, change_setting};
use bb_core::settings::{BACKUPS_DAILY, SettingValue};
use bb_core::time::SECONDS_PER_DAY;
use bb_dev_words::sample::{FieldPlan, IssuePlan, Layout};

use crate::error::{SampleError, Step};
use crate::generate::{AgentKey, Later, LeftBehind, World};
use crate::issues_setup::{Setup, create_one_field, project_ids};
use crate::large_check::Facts;
use crate::large_org::Words;
use crate::organization::Organization;

/// The number of days in a month the history is counted in.
const MONTH_DAYS: i64 = 30;
/// How long before the dataset ends the last issue is made, in seconds.
const END_ROOM: i64 = SECONDS_PER_DAY;

/// The large dataset.
#[derive(Clone, Debug)]
pub struct Large {
    issues: u32,
    layout: Layout,
    facts: Facts,
    /// A run of `--check`: every event makes its notifications, and the check fails when it found
    /// nothing to look at in what Guests and Contributors are told.
    check: bool,
    /// The keys of the agents, for `sign-in.txt`.
    agent_keys: Vec<AgentKey>,
    /// Only the documents, added to a dataset made before they were part of it.
    adding: bool,
}

impl Large {
    /// The large dataset with `issues` issues, or the number of `tools/dev/sample.json`; `check`
    /// is a run of `--check`.
    ///
    /// # Errors
    /// [`SampleError::Layout`] when `tools/dev/sample.json` is not usable.
    pub fn new(issues: Option<u32>, check: bool) -> Result<Self, SampleError> {
        let layout = Layout::bundled()?;
        Ok(Self {
            issues: issues.unwrap_or(layout.large.issues),
            layout,
            facts: Facts::default(),
            check,
            agent_keys: Vec::new(),
            adding: false,
        })
    }

    /// Only the documents of the large dataset with `issues` issues (the number it was made with),
    /// for [`crate::add_to`]: a dataset made before the documents gets them without being
    /// made again.
    ///
    /// # Errors
    /// [`SampleError::Layout`] when `tools/dev/sample.json` is not usable.
    pub fn documents_only(issues: Option<u32>) -> Result<Self, SampleError> {
        Ok(Self {
            adding: true,
            ..Self::new(issues, false)?
        })
    }

    /// What the check of the dataset needs to know; filled when the dataset is made.
    #[must_use]
    pub const fn facts(&self) -> &Facts {
        &self.facts
    }

    /// Whether this is a run of `--check`.
    #[must_use]
    pub const fn is_check(&self) -> bool {
        self.check
    }

    /// How many issues the dataset is made with.
    #[must_use]
    pub const fn issues(&self) -> u32 {
        self.issues
    }
}

impl Later for Large {
    fn history_seconds(&self) -> i64 {
        i64::from(self.layout.large.months) * MONTH_DAYS * SECONDS_PER_DAY + END_ROOM
    }

    fn left_behind(&self) -> LeftBehind {
        LeftBehind {
            agent_keys: self.agent_keys.clone(),
            ..LeftBehind::default()
        }
    }

    async fn after_people(&mut self, world: &World<'_>) -> Result<(), SampleError> {
        if self.adding {
            // A newer schema may ask for the index of the text search to be built again, as a
            // server does at its start.
            world
                .services
                .ctx(world.request())
                .rebuild_text_index_if_wanted()
                .await
                .map_err(|error| SampleError::step(Step::TextIndex, &error))?;
            self.facts.documents = Some(self.documents(world).await?);
            return Ok(());
        }
        Organization.after_people(world).await?;
        let names = self.layout.issues.clone();
        let mut plan = self.layout.large.clone();
        if self.check {
            plan.notified_percent = plan.check_notified_percent;
        }
        let token = world.administrator_session.to_owned();
        let setup = Setup::create(world, &token, &names).await?;
        let words = Words::read()?;
        let cost_center =
            cost_center(world, &token, &words.fields.cost_center, &names, &setup).await?;
        let begin = world.clock.now().as_second() + 3600;
        let end = world.start.as_second() - END_ROOM;
        let org = crate::large_org::grow(world, &plan, &self.layout, &words).await?;
        let (guests, contributors) = Facts::people(&org.folk);
        self.facts = Facts {
            guests,
            contributors,
            cost_center: Some(cost_center),
            documents: None,
        };
        let mut bank = crate::large_state::read(
            world,
            &setup,
            cost_center,
            &org,
            (&plan, &names),
            (world.clock.now(), &words),
        )
        .await?;
        bank.time = Some(
            crate::time_fields::starter_fields(
                world,
                &token,
                &self.layout.issues.work.time.cost_centers,
            )
            .await?,
        );
        let biggest = self.biggest();
        bank.releases =
            crate::large_views::create_releases(world, &token, &plan, &biggest, end).await?;
        crate::large_write::run(
            world,
            &bank,
            &org,
            crate::large_write::Span {
                issues: self.issues,
                begin,
                end,
            },
        )
        .await?;
        crate::large_views::mark_releases(world, &plan, &biggest, &bank.releases).await?;
        self.agent_keys =
            crate::large_agents::give_work(world, &org, &plan, &names.work.ai).await?;
        self.facts.documents = Some(self.documents(world).await?);
        switch_off_daily_backups(world).await
    }
}

impl Large {
    /// The documents (`crate::large_documents`), made as the administrator.
    async fn documents(
        &self,
        world: &World<'_>,
    ) -> Result<crate::large_documents::Made, SampleError> {
        let token = world.session_of(world.administrator()?).await?;
        crate::large_documents::create(
            world,
            &token,
            (&self.layout.large.documents, self.issues),
            &Words::read()?.documents,
            &self.biggest(),
        )
        .await
    }

    /// The short name of the biggest project: the first of the sample.
    fn biggest(&self) -> String {
        self.layout
            .issues
            .projects
            .first()
            .map(|project| project.short_name.clone())
            .unwrap_or_default()
    }
}

/// Switches *Create a backup every day* off, as an administrator does on *Backups*. A server that
/// starts on the dataset queues the backup of the day a few minutes after its start, and a copy of
/// the whole dataset beside the first scenarios of the benchmarks would measure the backup, not
/// them. A backup is measured on its own (*backup-large*), and the long run asks for its own.
/// The administrator signs in again: the history moved the clock past the end of the first
/// session.
async fn switch_off_daily_backups(world: &World<'_>) -> Result<(), SampleError> {
    let token = world.session_of(world.administrator()?).await?;
    world.tick();
    change_setting(
        &world.services.ctx(world.request()),
        ChangeSetting {
            version: None,
            session_token: token,
            scope: SettingsScope::Organization,
            key: BACKUPS_DAILY.definition().key().to_owned(),
            value: SettingValue::Bool(false),
        },
    )
    .await
    .map(|_| ())
    .map_err(|error| SampleError::step(Step::Settings, &error))
}

/// Makes the own field *Cost code* for every issue and hides it from Contributors, who may not
/// see what it is charged to.
async fn cost_center(
    world: &World<'_>,
    token: &str,
    name: &str,
    names: &IssuePlan,
    setup: &Setup,
) -> Result<bb_core::id::FieldId, SampleError> {
    world.tick();
    let projects = project_ids(world).await?;
    let plan = FieldPlan {
        name: name.to_owned(),
        kind: "text".to_owned(),
        issue_types: Vec::new(),
        projects: Vec::new(),
        choices: Vec::new(),
    };
    let field = create_one_field(world, token, &plan, names, &setup.types, &projects).await?;
    world
        .hide_from_contributors(token, field.id, Step::Levels)
        .await?;
    Ok(field.id)
}
