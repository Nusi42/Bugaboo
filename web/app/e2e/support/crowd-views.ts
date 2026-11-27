import { dataOf } from "@bugaboo/api-client";

import { ada, signInThroughApi, type ApiSession, type Instance, type Person } from "./accounts.ts";
import { saveBoard, shareWithWeb } from "./board.ts";
import { weekDays } from "./calendar-places.ts";
import { crowd, prepareCrowd } from "./crowd.ts";
import { changeUntilKept, crowdPerson, signedIn } from "./crowd-plan.ts";
import { createDashboard, resultsBox } from "./dashboards.ts";
import { createIssue } from "./issues.ts";
import { inOrder } from "./sequence.ts";

// Ten people on the views at the same time (architecture §11, "Ten people on the views", PLAN-06,
// PLAN-09, CFG-03, ISS-08, QRY-07): the crowd of the project WEB with a shared board, issues with
// due dates in this week, a release with issues planned for it, Ada's dashboard and Ada's saved
// search shared with WEB. The rules of the run are judged by `bb-load-check`
// (crates/bb-load-check/src/views.rs); what each person sees is checked here.

/** The priority of the cards of the board, which no other issue of the crowd has. */
const CARD_PRIORITY = "high";

/** How many issues each group has; WEB-1 to WEB-12 are the issues of the crowd. */
const GROUP = 5;
const FIRST = 13;

/** The readable IDs of `count` issues from the number `from` on. */
function keys(from: number, count: number): readonly string[] {
  return Array.from({ length: count }, (_, at) => `WEB-${String(from + at)}`);
}

/** The issues the scenarios work on, by their use, in the order they are made. */
export const viewIssues = {
  /** The card two people drop on two columns, then the cards the ten drop, two people to a card. */
  cards: keys(FIRST, GROUP + 1),
  /** Cards dropped while the workflow of WEB changes. */
  workflow: keys(FIRST + GROUP + 1, crowd.length),
  /** Issues due this week, dragged on the calendar and changed on their page. */
  dated: keys(FIRST + GROUP + 1 + crowd.length, GROUP),
  /** Issues planned for the release before it is retired, and issues free of it. */
  planned: keys(FIRST + 2 * GROUP + 1 + crowd.length, GROUP),
  free: keys(FIRST + 3 * GROUP + 1 + crowd.length, GROUP),
  /** Issues that nobody plans until the release is retired. */
  late: keys(FIRST + 4 * GROUP + 1 + crowd.length, 2),
} as const;

/** The release that is retired while people plan for it, and the names of the other things. */
export const viewNames = {
  board: "Crowd board",
  release: "2.5",
  dashboard: "Website this week",
  boxes: ["First", "Second", "Third"],
  search: "Website",
} as const;

/** The IDs of what the preparation made, for the scenarios of the same server. */
export const viewIds = { board: "", release: "", dashboard: "", search: "" };

/** The titles of the issues of `viewIssues`, in their order. */
const titles = [
  ...viewIssues.cards.map((_, at) => `Card ${String(at + 1)}`),
  ...viewIssues.workflow.map((_, at) => `Workflow card ${String(at + 1)}`),
  ...viewIssues.dated.map((_, at) => `Dated ${String(at + 1)}`),
  ...viewIssues.planned.map((_, at) => `Planned ${String(at + 1)}`),
  ...viewIssues.free.map((_, at) => `Free ${String(at + 1)}`),
  ...viewIssues.late.map((_, at) => `Late ${String(at + 1)}`),
];

/** Makes the release of WEB and plans issues for it; its ID. */
async function releaseWithIssues(admin: ApiSession): Promise<string> {
  const made = dataOf(
    await admin.client.POST("/api/v1/projects/{project}/releases", {
      params: { path: { project: "WEB" } },
      body: { name: viewNames.release, release_date: null },
    }),
  );
  const id = made.id ?? "";
  await inOrder(
    viewIssues.planned.map((key) => () => changeUntilKept(admin, key, { planned_for_release: id })),
  );
  return id;
}

/** Ada's saved search of WEB, shared with WEB; its ID. */
async function sharedSearch(admin: ApiSession): Promise<string> {
  const saved = dataOf(
    await admin.client.POST("/api/v1/saved-searches", {
      body: { name: viewNames.search, search_text: "project is WEB" },
    }),
  ).id;
  await shareWithWeb(admin, saved);
  return saved;
}

/** Gets the crowd ready with everything the scenarios of the views work on. */
export async function prepareViewsCrowd(server: Instance): Promise<void> {
  await prepareCrowd(server);
  const admin = await signInThroughApi(server, ada);
  await inOrder(titles.map((title) => () => createIssue(admin, "WEB", title)));
  await inOrder(
    viewIssues.dated.map(
      (key) => () => changeUntilKept(admin, key, { due_date: weekDays().today }),
    ),
  );
  // The board shows the cards of the scenes only: the crowd's own issues would push them off it.
  await inOrder(
    [...viewIssues.cards, ...viewIssues.workflow].map(
      (key) => () => changeUntilKept(admin, key, { priority: CARD_PRIORITY }),
    ),
  );
  viewIds.board = await saveBoard(
    admin,
    viewNames.board,
    { columns: null, rows: null, card_limits: [] },
    `project is WEB and priority is ${CARD_PRIORITY}`,
  );
  await shareWithWeb(admin, viewIds.board);
  viewIds.release = await releaseWithIssues(admin);
  viewIds.dashboard = (
    await createDashboard(
      admin,
      viewNames.dashboard,
      viewNames.boxes.map((title, at) =>
        resultsBox(title, { column: 0, row: at * 2, width: 3, height: 2 }),
      ),
    )
  ).id;
  viewIds.search = await sharedSearch(admin);
  await admin.dispose();
}

/** Ben of the crowd, the one whose change comes first. */
export const ben: Person = crowdPerson(1);

/** The ten people of the crowd, signed in through the API. */
export function tenSessions(server: Instance): Promise<readonly ApiSession[]> {
  return signedIn(server, crowd);
}

/** The status of an issue, by its key, as a person reads it. */
export async function statusKeyOf(session: ApiSession, key: string): Promise<string | undefined> {
  const read = dataOf(
    await session.client.GET("/api/v1/issues/{issue}", { params: { path: { issue: key } } }),
  );
  return read.issue.status?.key;
}
