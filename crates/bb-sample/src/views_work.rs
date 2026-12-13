//! Releases, boards and dashboards in the sample (M10 part 9, architecture §11): the work of the
//! part in the order a team would do it. A sub-project of *Website* gets a workflow of its own for
//! one issue type; the administrator creates the releases and plans bugs for them, and draws the
//! chains the relation map is shown on; Ana saves her board and her calendar, builds her dashboard,
//! shares it and pins both; Ben gets his weekly search by e-mail. Each step is in the file of its
//! kind of thing ([`crate::releases`], [`crate::relation_chains`], [`crate::boards`],
//! [`crate::dashboards`], [`crate::searches`]).

use bb_dev_words::sample::{OwnWorkflow, ViewsPlan};

use crate::error::SampleError;
use crate::generate::ADMINISTRATOR;
use crate::issues::Maker;
use crate::relation_chains::Chained;

impl Maker<'_, '_> {
    /// Part 9 (see the module); the issues of the chain and the hidden ones, which part 10 names.
    pub(crate) async fn set_up_views(&mut self, plan: &ViewsPlan) -> Result<Chained, SampleError> {
        let token = self.world.session_of(ADMINISTRATOR).await?;
        let sub_project = &plan.sub_project;
        crate::own_workflow::create(
            self.world,
            &token,
            &OwnWorkflow {
                project: sub_project.project.clone(),
                name: sub_project.name.clone(),
            },
            Some(self.type_named(&sub_project.issue_type)?),
        )
        .await?;
        self.create_releases(plan).await?;
        let chained = self.chain_the_issues(plan).await?;
        let board = self.save_board_and_calendar(plan).await?;
        self.build_dashboard_and_pin(plan, board).await?;
        self.mail_a_search(plan).await?;
        Ok(chained)
    }
}
