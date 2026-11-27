import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { signInThroughApi, type ApiSession } from "./accounts.ts";
import { openPlan } from "./demo-m8-common.ts";
import {
  good,
  type Instance,
  keyOfTitle,
  lea,
  timelinePlan,
  views,
  withoutATimer,
} from "./demo-m10-common.ts";
import { signIn } from "./flows.ts";
import { layoutOf } from "./layout.ts";
import { barOf, phoneItemOf } from "./timeline.ts";
import { openWarnings, warningAbout } from "./timeline-people.ts";

// Step 6 of the exit demo of M10 (`m10-exit-demo.spec.ts`): Lea switches *Deadline drivers* on in the
// plan of *Mobile app 2.0*; the chain that sets its end is outlined, and the loop of *blocks* kept
// from before shows its warning on the timeline of its project. Step 5 is `demo-m10-release.ts`.

/** The address of the timeline of a project's issues with *Deadline drivers* on, grouped as `group` says. */
export function timelineOf(project: string, group = ""): string {
  const search = encodeURIComponent(`project is ${project}`);
  const grouped = group === "" ? "" : `&group=${encodeURIComponent(group)}`;
  return `/search?s=${search}&show=timeline${grouped}&drivers=1`;
}

/** How far around today the plan of the step is read, in days. */
const BEFORE_DAYS = 30;
const AFTER_DAYS = 90;
/** The milliseconds of a day. */
const DAY_MS = 86_400_000;

/** The date `days` from today, as the API takes a day. */
function dayFromNow(days: number): string {
  return new Date(Date.now() + days * DAY_MS).toISOString().slice(0, "YYYY-MM-DD".length);
}

/** The Issue IDs of the issues that set the end of the goal, as the plan of the server names them for the person. */
async function driversOfTheGoal(session: ApiSession): Promise<readonly string[]> {
  const plan = dataOf(
    await session.client.POST("/api/v1/timeline", {
      body: {
        search_text: "",
        project: timelinePlan.project,
        timeline: {
          start_field: null,
          end_field: null,
          plan_by_effort: false,
          deadline_drivers: true,
          zoom: "week",
        },
        first: dayFromNow(-BEFORE_DAYS),
        last: dayFromNow(AFTER_DAYS),
      },
    }),
  );
  const keys = new Map<string, string>();
  for (const row of plan.rows) {
    keys.set(row.issue.id ?? "", row.issue.readable_id ?? "");
  }
  const drivers: string[] = [];
  for (const driver of plan.drivers) {
    for (const end of driver.ends) {
      if (end.kind === "goal") {
        drivers.push(keys.get(driver.issue) ?? "");
      }
    }
  }
  return drivers;
}

/** Each driver says it sets the end: outlined on a computer, *Sets the end* in words on a phone. */
async function driversAreMarked(page: Page, drivers: readonly string[]): Promise<void> {
  await Promise.all(
    drivers.map((key) =>
      layoutOf(page) === "computer"
        ? expect(barOf(page, key)).toHaveAttribute("data-state", /\bdriver\b/u)
        : expect(phoneItemOf(page, key)).toContainText(t("timeline.sets-end-short")),
    ),
  );
}

/** Step 6: deadline drivers show what sets the end of *Mobile app 2.0*, and the loop of *blocks* warns. */
export async function deadlineDriversShowTheEnd(page: Page, server: Instance): Promise<void> {
  const session = await signInThroughApi(server, lea());
  const drivers = await driversOfTheGoal(session);
  const [first = "", second = ""] = views.loop.titles;
  const [firstKey, secondKey] = [
    await keyOfTitle(session, views.loop.project, first),
    await keyOfTitle(session, views.loop.project, second),
  ];
  await session.dispose();
  expect(drivers.length).toBeGreaterThan(0);
  await withoutATimer(server, lea());
  await signIn(page, lea());
  await openPlan(page, false);
  await page.getByText(t("timeline.deadline-drivers"), { exact: true }).click();
  await expect(page.getByRole("switch", { name: t("timeline.deadline-drivers") })).toBeChecked();
  await driversAreMarked(page, drivers);
  await good(page, "06-deadline-drivers");
  // The loop of *blocks* of the other project: its issues wait for each other, and the list says so.
  await page.goto(timelineOf(views.loop.project));
  // The second issue of the loop waits for the first, which waits for the last.
  const warnings = await openWarnings(page);
  await expect(
    warningAbout(warnings, t("plan-warning.loop", { issue: secondKey, other: firstKey })),
  ).toBeVisible();
  await good(page, "06-a-loop-left-from-before");
}
