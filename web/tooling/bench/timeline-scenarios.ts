import { dataOf, pageSizeDefault } from "@bugaboo/api-client";

import layout from "../../../tools/dev/sample.json" with { type: "json" };
import { timed } from "../../app/e2e/support/perf.ts";
import { utcDayFromToday } from "./reads.ts";
import { type Context, type Scenario } from "./scenarios.ts";

// The scenarios of the timeline on the large dataset (M8 WP-12, PLAN-01, PLAN-12, PERF-01),
// registered in the list of `scenarios.ts` with those of the totals (`totals-scenarios.ts`). Their data is made by the large
// dataset itself: a share of the issues of the biggest project has a start date, a due date and an
// estimate (`large.datedPercent` of `tools/dev/sample.json`). Beside them, the relation map of an
// issue (ISS-16), walked through the relations and the parents the large dataset makes.

const RUNS = 200;

/**
 * The span the timeline looks at, the longest a request may ask for (a year): it reaches back far
 * enough to hold the dated issues of a dataset that is some months old (they start within
 * `large.datedDays` days after the day it was made) and ahead to the end of the year.
 */
const DAYS_BEHIND = 180;
const DAYS_AHEAD = 185;

/** How many bars a page must hold at least: an empty page is never timed. */
const MIN_BARS = 20;

/** What a page of the timeline is worked out with: *Plan by effort* and *Deadline drivers*. */
interface TimelineWays {
  readonly byEffort: boolean;
  readonly drivers: boolean;
}

/**
 * A page of the timeline of the biggest project: the rows with their bars, the dependencies and the
 * warnings, worked out once on the server, with or without *Plan by effort* and *Deadline drivers*.
 * A page with fewer than `MIN_BARS` bars (a dataset made without dates, or too old) fails the run
 * instead of being timed.
 */
async function timelinePage(context: Context, ways: TimelineWays): Promise<number> {
  const asked = await timed(() =>
    context.session.client.POST("/api/v1/timeline", {
      body: {
        search_text: "",
        project: context.big,
        timeline: {
          start_field: null,
          end_field: null,
          plan_by_effort: ways.byEffort,
          zoom: "week",
          deadline_drivers: ways.drivers,
        },
        first: utcDayFromToday(-DAYS_BEHIND),
        last: utcDayFromToday(DAYS_AHEAD),
        limit: pageSizeDefault,
      },
    }),
  );
  const bars = dataOf(asked.value).rows.length;
  if (bars < MIN_BARS) {
    throw new Error(
      `The timeline of ${context.big} has ${String(bars)} bars, fewer than ${String(MIN_BARS)}: make the dataset again (dates start within ${String(layout.large.datedDays)} days of its day).`,
    );
  }
  return asked.ms;
}

/** How many steps away the map of the relation map's scenario walks. */
const MAP_STEPS = 3;

/** The map of an issue of the context, three steps away, with every kind and *part of*. */
async function mapOfIssue(context: Context, round: number): Promise<number> {
  const issue = context.issues[round % context.issues.length] ?? "";
  const asked = await timed(() =>
    context.session.client.GET("/api/v1/issues/{issue}/map", {
      params: { path: { issue }, query: { steps: MAP_STEPS } },
    }),
  );
  dataOf(asked.value);
  return asked.ms;
}

export const timelineScenarios: readonly Scenario[] = [
  {
    // The timeline route for the biggest project, a page of rows (PLAN-01).
    name: "timeline-biggest-project",
    budget: "timeline",
    runs: RUNS,
    once: (context) => timelinePage(context, { byEffort: false, drivers: false }),
  },
  {
    // The same with *Plan by effort*: the bars are worked out from work times, shares and holidays.
    name: "timeline-biggest-project-by-effort",
    budget: "timeline",
    runs: RUNS,
    once: (context) => timelinePage(context, { byEffort: true, drivers: false }),
  },
  {
    // The same with *Deadline drivers*: the walk back along the dependencies of the page (PLAN-05).
    name: "timeline-biggest-project-drivers",
    budget: "timeline",
    runs: RUNS,
    once: (context) => timelinePage(context, { byEffort: false, drivers: true }),
  },
  {
    // The map of an issue, three steps away: each step stops inside its statement at 200 issues.
    name: "relation-map-three-steps",
    budget: "search",
    runs: RUNS,
    once: mapOfIssue,
  },
];
