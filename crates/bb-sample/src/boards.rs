//! A board and a calendar in the sample (M10 part 9, PLAN-06, PLAN-09): the person of the plan saves
//! a search of *Website* shown as a board, columns by status and rows by the field of the plan, with
//! a card limit on *In progress*, and one shown as a calendar. Made through the use cases the
//! screens call, one change a second of the sample's clock.

use bb_app::saved_searches::{SaveSearch, save_search};
use bb_core::id::SavedSearchId;
use bb_core::message::{self, Message};
use bb_core::saved_search::{BoardOptions, CalendarOptions, CardLimit, Presentation, ViewKind};
use bb_dev_words::sample::ViewsPlan;

use crate::error::{SampleError, Step};
use crate::issues::Maker;
use crate::issues_setup::{id_in, json};

impl Maker<'_, '_> {
    /// Saves a search of the person at `person` with `presentation`.
    pub(crate) async fn save_as(
        &self,
        person: usize,
        (name, text): (&str, &str),
        presentation: Presentation,
    ) -> Result<SavedSearchId, SampleError> {
        let token = self.world.session_of(person).await?;
        self.world.tick();
        let saved = json(
            save_search(
                &self.world.services.ctx(self.world.request()),
                SaveSearch {
                    session_token: token,
                    name: name.to_owned(),
                    text: text.to_owned(),
                    presentation,
                },
            )
            .await,
            Step::SavedSearches,
        )?;
        id_in(&saved, "id")
    }

    /// Part 9: the board and the calendar of the person; the board is answered, for her pins.
    pub(crate) async fn save_board_and_calendar(
        &self,
        plan: &ViewsPlan,
    ) -> Result<SavedSearchId, SampleError> {
        let person = self.person_named(&plan.person)?;
        let board = Presentation {
            view: ViewKind::Board,
            board: Some(BoardOptions {
                columns: None,
                rows: Some(plan.board.rows.clone()),
                only_this_project: false,
                limits: vec![CardLimit {
                    column: Some(Message::from(message::STATUS_IN_PROGRESS).render()),
                    limit: plan.board.card_limit,
                }],
            }),
            ..Presentation::default()
        };
        let id = self
            .save_as(person, (&plan.board.name, &plan.board.text), board)
            .await?;
        let calendar = Presentation {
            view: ViewKind::Calendar,
            calendar: Some(CalendarOptions::default()),
            ..Presentation::default()
        };
        self.save_as(person, (&plan.calendar.name, &plan.calendar.text), calendar)
            .await?;
        Ok(id)
    }
}
