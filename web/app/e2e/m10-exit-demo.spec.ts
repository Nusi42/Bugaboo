import { anaBuildsADashboardAndSharesIt } from "./support/demo-m10-dashboard.ts";
import { oneBoardCoversWebsiteAndItsSubProjects } from "./support/demo-m10-across.ts";
import { leaDragsACardAcrossTheBoard } from "./support/demo-m10-board.ts";
import { leaDragsAnIssueAcrossTheCalendar } from "./support/demo-m10-calendar.ts";
import { benGetsHisWeeklySearchByEMail, turnTheTestMailOn } from "./support/demo-m10-mail.ts";
import {
  anaWalksABlockingChain,
  bensMapShowsNoHiddenChain,
  STEP_TIMEOUT_MS,
} from "./support/demo-m10-map.ts";
import { anaPinsHerBoardAndHerDashboard } from "./support/demo-m10-pins.ts";
import { aBugIsPlannedAndTheTimelineWarns } from "./support/demo-m10-release.ts";
import { deadlineDriversShowTheEnd } from "./support/demo-m10-timeline.ts";
import { test } from "./support/fixtures.ts";

// The exit demo of M10 (docs/04-milestones.md, broken into steps in docs/milestones/M10/README.md) on
// the sample organization, as it can be repeated by hand with `cargo xtask dev --sample`: the relation
// map of a blocking chain, as Ana sees it and as Ben sees it around an issue he may not see; a card
// dragged across the board and an issue across the calendar; a bug found in one release and planned
// for the next, and the timeline's warning; deadline drivers; a dashboard of ready-made boxes, shared;
// pins; Ben's weekly e-mailed search; and one board over a project and its sub-projects. Every step is
// good in the four themes on a phone and on a computer, and with `BB_SCREENSHOT_DIR` set the same run
// takes the pictures (`<folder>/M10/exit-demo/<step>-<phone|computer>-<theme>.png`).
//
// Steps 3, 4 and 5 are Lea's, not Ana's as the plan of the milestone wrote: in the sample Ana is a
// Contributor on *Website* through the group *External*, who may move no card and change no date or
// release there, and the earlier demos rely on that role. Lea Fischer is a Team member. The e-mail of
// step 9 is sent by the job at its hour, which a browser test cannot wait for: `exit_demo_m10.rs` of
// `bb-server` proves it on both databases (see `demo-m10-mail.ts`).

test.use({
  sample: true,
  // Ben's e-mailed search goes to the mail server of the test (step 9).
  preparation: { run: turnTheTestMailOn },
});
// A step signs in, works and takes its pictures in four themes.
test.describe.configure({ mode: "serial", timeout: STEP_TIMEOUT_MS });

test("1. Ana walks a blocking chain on the relation map", async ({ page, server }) => {
  await anaWalksABlockingChain(page, server);
});

test("2. Ben's map shows no chain through an issue he may not see", async ({ page, server }) => {
  await bensMapShowsNoHiddenChain(page, server);
});

test("3. Lea drags a card across the board", async ({ page, server }) => {
  await leaDragsACardAcrossTheBoard(page, server);
});

test("4. Lea drags an issue across the calendar", async ({ page, server }) => {
  await leaDragsAnIssueAcrossTheCalendar(page, server);
});

test("5. A bug found in 2.4 is planned for 2.5, and the timeline warns", async ({
  page,
  server,
}) => {
  await aBugIsPlannedAndTheTimelineWarns(page, server);
});

test("6. Deadline drivers show what sets the end of Mobile app 2.0", async ({ page, server }) => {
  await deadlineDriversShowTheEnd(page, server);
});

test("7. Ana builds a dashboard from ready-made boxes and shares it", async ({ page, server }) => {
  await anaBuildsADashboardAndSharesIt(page, server);
});

test("8. Ana pins her board and her dashboard", async ({ page, server }) => {
  await anaPinsHerBoardAndHerDashboard(page, server);
});

test("9. Ben gets his weekly search by e-mail", async ({ page, server }) => {
  await benGetsHisWeeklySearchByEMail(page, server);
});

test("10. One board covers Website and its sub-projects", async ({ page, server }) => {
  await oneBoardCoversWebsiteAndItsSubProjects(page, server);
});
