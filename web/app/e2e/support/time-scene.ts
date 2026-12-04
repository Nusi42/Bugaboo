import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { paths } from "../../src/shared/paths.ts";
import { signedInAdmin } from "./access.ts";
import { thisDevice } from "./api.ts";
import { createIssue } from "./issues.ts";
import { layoutOf } from "./layout.ts";
import {
  clearTimer,
  giveDefaults,
  startedMinutesAgo,
  timerRunsLong,
  startTimerOn,
} from "./time.ts";
import { endWorkDayIfRunning, workDayRuns } from "./work-day.ts";

export { endWorkDayIfRunning, workDayRuns } from "./work-day.ts";

/** The button that is the running timer, on the issue with this ID, in the page or in the part of it given. */
export function chipOf(page: Page | Locator, issue: string) {
  return page.getByRole("button", {
    name: new RegExp(`^${t("time.timer.running-on")} ${issue}`, "u"),
  });
}

/** An issue with defaults for its time, a timer that ran 42 minutes on it, and a work day that runs. */
export async function scene(server: Parameters<typeof signedInAdmin>[0]) {
  const admin = await signedInAdmin(server);
  const issue = await createIssue(admin, "WEB", "Login fails after password reset");
  await giveDefaults(admin, issue);
  await clearTimer(admin);
  await endWorkDayIfRunning(admin);
  await startTimerOn(admin, issue);
  await startedMinutesAgo(admin, 42);
  await admin.client.POST("/api/v1/me/work-days/start", { body: thisDevice });
  return { admin, issue };
}

/** Longer than any work day: the minutes a timer is started back to run long. */
const LONG_RUN_MINUTES = 1000;

/** How long the job that marks a long timer may take, in the test server. */
const LONG_JOB_WAIT_MS = 120_000;

/** An issue and a timer that has run longer than a work day, once the server has marked it so. */
export async function longScene(server: Parameters<typeof signedInAdmin>[0]) {
  const idle = await idleScene(server);
  await idle.start();
  await startedMinutesAgo(idle.admin, LONG_RUN_MINUTES);
  await expect.poll(() => timerRunsLong(idle.admin), { timeout: LONG_JOB_WAIT_MS }).toBe(true);
  return idle;
}

/**
 * Makes the line of today's hours in the sidebar `lines` lines higher than it is, as it grows when it wraps after
 * hours of work (a style, so a new clock does not undo it). Returns its height before and after.
 */
export function growWorkDayLine(
  page: Page,
  lines: number,
): Promise<{ readonly before: number; readonly after: number }> {
  const line = page.getByRole("region", { name: t("time.work-day.region") }).locator("p");
  return line.evaluate((element, more) => {
    const before = element.getBoundingClientRect().height;
    // By the size of the letters (the line height may be `normal`, which is no number).
    const size = Number(getComputedStyle(element).fontSize.replace("px", ""));
    element.style.minHeight = `${before + more * size * 1.5}px`;
    return { before, after: element.getBoundingClientRect().height };
  }, lines);
}

/** The timer part of the sidebar or the bar and the work day, whichever the window shows. */
export async function waitForParts(page: Page, issue: string): Promise<void> {
  await expect(chipOf(page, issue)).toBeVisible();
  await expect(page.getByText(/^Working since/u)).toBeVisible();
}

/** An issue, and the way to make the timer stand still and the work day not run, as before the first picture. */
export async function idleScene(server: Parameters<typeof signedInAdmin>[0]) {
  const admin = await signedInAdmin(server);
  const issue = await createIssue(admin, "WEB", "Paper runs out");
  await giveDefaults(admin, issue);
  const reset = async (): Promise<void> => {
    await clearTimer(admin);
    await endWorkDayIfRunning(admin);
  };
  await reset();
  const start = (): Promise<void> => startTimerOn(admin, issue);
  const workDayStarted = (): Promise<boolean> => workDayRuns(admin);
  return {
    admin,
    issue,
    reset,
    start,
    workDayStarted,
    dispose: () => admin.dispose(),
  };
}

/**
 * Opens a page that shows the timer and the work day once. On a computer a *Home* made on a phone keeps the box
 * *My timer* beside the timer of the sidebar, so the test opens *Notifications*; on a phone the box *My timer* of
 * *Home* is the timer.
 */
export async function openTimerPage(page: Page): Promise<void> {
  await page.goto(layoutOf(page) === "phone" ? paths.home : paths.notifications);
}
