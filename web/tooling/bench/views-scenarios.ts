import { dataOf, pageSizeMax, type Schema, type SearchWord } from "@bugaboo/api-client";

import { statusNames } from "../../app/e2e/support/board.ts";
import { timed } from "../../app/e2e/support/perf.ts";
import { bodyOf, type AskedBox } from "../../app/src/shared/box-body.ts";
import { type BudgetName } from "./budgets.generated.ts";
import { utcDayFromToday } from "./reads.ts";
import { type Context, type Scenario } from "./scenarios.ts";

// The scenarios of the views of a project on the large dataset (PLAN-06, PLAN-09, ISS-08, PERF-01):
// the board and the calendar of the biggest project, the page *Releases* of it, and the read of
// each ready-made box of a dashboard (CFG-03), asked for that project and its first release. They are
// registered in the list of `scenarios.ts` with the other views of a search. Their data is made by
// the large dataset itself: the dates of a share of the issues of the biggest project
// (`large.datedPercent` of `tools/dev/sample.json`) and its releases.

const RUNS = 200;

/** How many cards one cell of the board holds at first, as the screen asks (`cardsPerCell`). */
const CARDS_PER_CELL = 20;

/** The field the rows of the board come from: the people the issues are assigned to. */
const BOARD_ROWS: SearchWord = "assigned to";

/** The card limit of *In progress*, as the board of the sample sets one. */
const PROGRESS_LIMIT = 3;

/** How many cards a board or a calendar must show at least: an empty view is never timed. */
const MIN_SHOWN = 20;

/** Fails the run when a view shows fewer than `MIN_SHOWN` issues, instead of timing an empty one. */
function enoughShown(view: string, context: Context, shown: number): void {
  if (shown < MIN_SHOWN) {
    throw new Error(
      `The ${view} of ${context.big} shows ${String(shown)} issues, fewer than ${String(MIN_SHOWN)}: make the dataset again.`,
    );
  }
}

/** The board of the biggest project: a column for each status, a row for each person, a card limit. */
async function boardPage(context: Context): Promise<number> {
  const asked = await timed(() =>
    context.session.client.POST("/api/v1/board", {
      body: {
        search_text: "",
        project: context.big,
        board: {
          columns: null,
          rows: BOARD_ROWS,
          card_limits: [{ column: statusNames.progress, limit: PROGRESS_LIMIT }],
        },
        limit: CARDS_PER_CELL,
      },
    }),
  );
  let shown = 0;
  for (const cell of dataOf(asked.value).cells) {
    shown += cell.cards.length;
  }
  enoughShown("board", context, shown);
  return asked.ms;
}

/**
 * The window of the calendar: six weeks, the most a request may ask for, starting two weeks from
 * today, where the due dates of the dated issues of a dataset made in the last weeks lie (they start
 * within `large.datedDays` days after the day it was made).
 */
const CALENDAR_STARTS_IN_DAYS = 14;
const CALENDAR_DAYS = 41;

/** The calendar of the biggest project by *Due date*, a month as the screen shows it. */
async function calendarMonth(context: Context): Promise<number> {
  const asked = await timed(() =>
    context.session.client.POST("/api/v1/calendar", {
      body: {
        search_text: "",
        project: context.big,
        calendar: { dates_field: null, span: "month" },
        first: utcDayFromToday(CALENDAR_STARTS_IN_DAYS),
        last: utcDayFromToday(CALENDAR_STARTS_IN_DAYS + CALENDAR_DAYS),
      },
    }),
  );
  enoughShown("calendar", context, dataOf(asked.value).entries.length);
  return asked.ms;
}

/** The list of the page *Releases* of the biggest project: its releases and those above it. */
async function releasesOfProject(context: Context): Promise<number> {
  return (
    await timed(() =>
      context.session.client.GET("/api/v1/projects/{project}/releases", {
        params: { path: { project: context.big }, query: { limit: pageSizeMax } },
      }),
    )
  ).ms;
}

/** The fields the page *Releases* counts the issues of each release by. */
const RELEASE_FIELDS: readonly SearchWord[] = ["planned for release", "found in release"];

/** The counts of the page *Releases*: the totals of the project grouped by each release field, at once. */
async function releaseCounts(context: Context): Promise<number> {
  return (
    await timed(() =>
      Promise.all(
        RELEASE_FIELDS.map((by) =>
          context.session.client.POST("/api/v1/search/totals", {
            body: { q: `project within ${context.big}`, by, sums: ["count"] },
          }),
        ),
      ),
    )
  ).ms;
}

/**
 * The budget of the read of each ready-made box: a box that reads a search has the budget of a
 * search, the small timeline that of the timeline, and the boxes of the person's own time and timer
 * that of a page. The record names every ready-made box, so a new one cannot be left unmeasured.
 */
const BOX_BUDGETS = {
  "my-open-issues": "search",
  "due-soon": "search",
  "open-bugs-by-priority": "search",
  "issues-by-status-group": "search",
  "progress-of-a-release": "search",
  "my-time-this-week": "page",
  "time-on-this-search": "search",
  "small-timeline-of-a-search": "timeline",
  "my-timer": "page",
  "recent-changes-in-this-project": "search",
} as const satisfies Record<Schema<"ReadyMade">, BudgetName>;

/** The ready-made boxes as *Add box* adds them for the biggest project and its first release, read once. */
let readyMade: Promise<ReadonlyMap<string, AskedBox>> | undefined;

/** Asks the server for the ready-made boxes with the project and the release they ask for answered. */
async function readyMadeOf(context: Context): Promise<ReadonlyMap<string, AskedBox>> {
  const { client } = context.session;
  const releases = dataOf(
    await client.GET("/api/v1/projects/{project}/releases", {
      params: { path: { project: context.big }, query: { limit: pageSizeMax } },
    }),
  );
  const release = releases.items[0]?.id ?? undefined;
  if (release === undefined) {
    throw new Error(`${context.big} has no release: make the dataset again.`);
  }
  const listed = dataOf(
    await client.GET("/api/v1/dashboards/ready-made-boxes", {
      params: { query: { project: context.big, release } },
    }),
  );
  // A box that is not on a dashboard yet has no ID, as *Add box* asks for its preview.
  return new Map(listed.boxes.map((item) => [item.which, { ...bodyOf(item.box), id: null }]));
}

/** The read of one ready-made box, as the preview of *Add box* asks for it. */
async function readyMadeBox(context: Context, which: string): Promise<number> {
  readyMade ??= readyMadeOf(context);
  const box = (await readyMade).get(which);
  if (box === undefined) {
    throw new Error(`The server offers no ready-made box ${which}.`);
  }
  const asked = await timed(() =>
    context.session.client.POST("/api/v1/dashboards/box-preview", { body: box }),
  );
  dataOf(asked.value);
  return asked.ms;
}

/** One scenario for each ready-made box, each on the budget of its read. */
const boxScenarios: Scenario[] = [];
for (const [which, budget] of Object.entries(BOX_BUDGETS)) {
  boxScenarios.push({
    name: `dashboard-box-${which}`,
    budget,
    runs: RUNS,
    once: (context) => readyMadeBox(context, which),
  });
}

export const viewScenarios: readonly Scenario[] = [
  ...boxScenarios,
  {
    // The board of the biggest project with rows by person (PLAN-06): one search for the cells.
    name: "board-biggest-project",
    budget: "search",
    runs: RUNS,
    once: boardPage,
  },
  {
    // The calendar of the biggest project, a month by *Due date* (PLAN-09).
    name: "calendar-month-biggest-project",
    budget: "search",
    runs: RUNS,
    once: calendarMonth,
  },
  {
    // The list of releases of a project (ISS-08), within the budget of a page.
    name: "releases-of-a-project",
    budget: "page",
    runs: RUNS,
    once: releasesOfProject,
  },
  {
    // The counts beside the releases: two totals of the biggest project, each a search.
    name: "release-counts-of-a-project",
    budget: "search",
    runs: RUNS,
    once: releaseCounts,
  },
];
