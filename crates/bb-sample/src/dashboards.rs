//! A dashboard and pins in the sample (M10 part 9, CFG-03, CFG-05): the person of the plan builds a
//! dashboard from the ready-made boxes of the plan, shares it with the project of the plan, and pins
//! her board and her dashboard to her sidebar, in that order. Made through the use cases the screens
//! call, one change a second of the sample's clock.

use bb_app::dashboards::{CreateDashboard, ShareDashboard, create_dashboard, share_dashboard};
use bb_app::pins::{PinRequest, pin_to_sidebar};
use bb_core::dashboard::{BoxSpec, GRID_COLUMNS, ReadyMade, ready_made};
use bb_core::id::{DashboardId, SavedSearchId};
use bb_core::message::Message;
use bb_core::pin::PinKind;
use bb_core::saved_search::ShareTarget;
use bb_dev_words::sample::ViewsPlan;

use crate::error::{SampleError, Step};
use crate::issues::Maker;
use crate::issues_setup::{id_in, json};

/// The ready-made boxes of the plan, two side by side in each row, each row as high as the higher
/// of its two boxes.
fn boxes_of(words: &[String]) -> Result<Vec<BoxSpec>, SampleError> {
    let mut boxes = Vec::new();
    let (mut column, mut row, mut row_height) = (0, 0, 0);
    for word in words {
        let entry = ReadyMade::from_code(word)
            .and_then(ready_made)
            .ok_or_else(|| SampleError::NotMade(word.clone()))?;
        if column + entry.width > GRID_COLUMNS {
            (column, row, row_height) = (0, row + row_height, 0);
        }
        let title = Message::from(entry.which.title()).render();
        boxes.push(entry.spec(title, column, row));
        column += entry.width;
        row_height = row_height.max(entry.height);
    }
    Ok(boxes)
}

impl Maker<'_, '_> {
    /// Part 9: the dashboard of the person, shared with the project, and her pins of `board` and
    /// of the dashboard.
    pub(crate) async fn build_dashboard_and_pin(
        &self,
        plan: &ViewsPlan,
        board: SavedSearchId,
    ) -> Result<(), SampleError> {
        let person = self.person_named(&plan.person)?;
        let token = self.world.session_of(person).await?;
        let ctx = self.world.services.ctx(self.world.request());
        self.world.tick();
        let made = json(
            create_dashboard(
                &ctx,
                CreateDashboard {
                    session_token: token.clone(),
                    name: plan.dashboard.name.clone(),
                    boxes: boxes_of(&plan.dashboard.boxes)?,
                },
            )
            .await,
            Step::SavedSearches,
        )?;
        let dashboard: DashboardId = id_in(&made, "id")?;
        self.world.tick();
        json(
            share_dashboard(
                &ctx,
                ShareDashboard {
                    session_token: token.clone(),
                    dashboard,
                    target: ShareTarget::Project(self.world.project_named(&plan.project).await?),
                },
            )
            .await,
            Step::SavedSearches,
        )?;
        for (kind, target) in [
            (PinKind::SavedSearch, board.to_string()),
            (PinKind::Dashboard, dashboard.to_string()),
        ] {
            self.world.tick();
            pin_to_sidebar(
                &ctx,
                PinRequest {
                    session_token: token.clone(),
                    kind,
                    target,
                    project: None,
                },
            )
            .await
            .map_err(|error| SampleError::step(Step::SavedSearches, &error))?;
        }
        Ok(())
    }
}
