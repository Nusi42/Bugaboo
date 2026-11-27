import { dataOf, pageSizeMax, type SearchWord } from "@bugaboo/api-client";

import { statusNames } from "../../app/e2e/support/board.ts";
import { timed } from "../../app/e2e/support/perf.ts";
import { utcDayFromToday } from "./reads.ts";
import { type Context, type Scenario } from "./scenarios.ts";

// The scenarios of the views of a project on the large dataset (PLAN-06, PLAN-09, ISS-08, PERF-01):
// the board and the calendar of the biggest project, and the page *Releases* of it. They are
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

export const viewScenarios: readonly Scenario[] = [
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
