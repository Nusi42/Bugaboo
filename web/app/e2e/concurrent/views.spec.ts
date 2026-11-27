import { prepareViewsCrowd } from "../support/crowd-views.ts";
import { tenPeopleDragCards } from "../support/crowd-views-board.ts";
import { twoTabsChangeOneDashboard } from "../support/crowd-views-dashboard.ts";
import { aReleaseRetiredUnderLoad, anUnsharedSearchPauses } from "../support/crowd-views-more.ts";
import { aCalendarDragAndAPageEdit } from "../support/crowd-views-steps.ts";
import { aMoveWhileTheWorkflowChanges } from "../support/crowd-views-workflow.ts";
import { test } from "../support/fixtures.ts";

// Ten people on the views at the same time (architecture §11, "Ten people on the views", PLAN-06,
// PLAN-09, CFG-03, ISS-08, QRY-07, TEST-CONCURRENT): the people drag cards on one board, two of them
// one card; a card is dropped after its workflow changed; a day dragged on the calendar meets a due
// date typed on the issue page; two tabs change one dashboard; a release is retired while issues are
// planned for it; and a saved search stops being shared while its people set their e-mailed searches.
// No change is lost. The rules of the run are judged by `bb-load-check`
// (crates/bb-load-check/src/views.rs) and the tests of the server of the same names, on both
// databases; the browsers here show what a person sees of it.

test.use({ preparation: { run: prepareViewsCrowd } });
test.describe.configure({ mode: "serial" });

test("plan_06_ten_people_drag_cards_and_no_status_is_lost", async ({
  browser,
  server,
  viewport,
  hasTouch,
}) => {
  await tenPeopleDragCards(browser, server, { viewport, hasTouch });
});

test("plan_06_a_move_while_the_workflow_changes_is_judged_by_the_newer_workflow", async ({
  browser,
  server,
  viewport,
  hasTouch,
}) => {
  await aMoveWhileTheWorkflowChanges(browser, server, { viewport, hasTouch });
});

test("plan_09_a_calendar_drag_and_a_page_edit_of_one_due_date_ask_keep_or_use_mine", async ({
  browser,
  server,
  viewport,
  hasTouch,
}) => {
  await aCalendarDragAndAPageEdit(browser, server, { viewport, hasTouch });
});

test("cfg_03_two_tabs_changing_one_dashboard_lose_nothing", async ({
  browser,
  server,
  viewport,
  hasTouch,
}) => {
  await twoTabsChangeOneDashboard(browser, server, { viewport, hasTouch });
});

test("iss_08_a_retired_release_stays_on_its_issues_under_load", async ({
  browser,
  server,
  viewport,
  hasTouch,
}) => {
  await aReleaseRetiredUnderLoad(browser, server, { viewport, hasTouch });
});

test("qry_07_an_unshared_search_pauses_its_schedules_while_they_send", async ({
  browser,
  server,
  viewport,
  hasTouch,
}) => {
  await anUnsharedSearchPauses(browser, server, { viewport, hasTouch });
});
