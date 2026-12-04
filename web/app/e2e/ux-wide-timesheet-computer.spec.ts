import { t } from "@bugaboo/messages";
import type { Locator, Page } from "@playwright/test";

import { paths } from "../src/shared/paths.ts";
import { ada, bob } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { longScene } from "./support/time-scene.ts";
import { openDay } from "./support/timesheet.ts";
import { bobsWeek, PAST, prepareTimesheet } from "./support/timesheet-data.ts";

// The timesheet on a wide screen (UX §4.9): what the grid has beyond the days and the total goes to Issue, Activity and
// Cost center as 2 : 1 : 1, and the note of a long timer that floats over the page covers none of its rows.

test.use({ preparation: { run: prepareTimesheet } });
test.setTimeout(180_000);

/** The widths of the columns of the grid that hold words: Issue, Activity and Cost center. */
function wordColumns(page: Page): Promise<readonly number[]> {
  return page
    .locator("[data-part~='sheet.table'] col")
    .evaluateAll((columns: readonly HTMLElement[]) =>
      columns.slice(0, 3).map((column) => column.getBoundingClientRect().width),
    );
}

/** The width of the column Activity. */
async function activityWidth(page: Page): Promise<number> {
  const [, activity = 0] = await wordColumns(page);
  return activity;
}

for (const width of [2560, 1920]) {
  test(`ux_wide the words of the timesheet share its room as 2 to 1 to 1 at ${String(width)}`, async ({
    page,
    server,
  }) => {
    await bobsWeek(server);
    await page.setViewportSize({ width, height: 1000 });
    await signIn(page, bob);
    await openDay(page, PAST, 3, false);
    // The grid is drawn once the week is read.
    await expect.poll(() => activityWidth(page)).toBeGreaterThanOrEqual(96);
    const [issue = 0, activity = 0, costCenter = 0] = await wordColumns(page);
    expect(Math.abs(costCenter - activity)).toBeLessThanOrEqual(1);
    expect(Math.abs(issue - 2 * activity)).toBeLessThanOrEqual(2);
  });
}

/** Whether the bottom of the one stands above the top of the other. */
async function above(first: Locator, second: Locator): Promise<boolean> {
  const [one, other] = await Promise.all([first.boundingBox(), second.boundingBox()]);
  return (one?.y ?? 0) + (one?.height ?? 0) <= (other?.y ?? 0);
}

test("ux_wide the note of a long timer covers no row of the timesheet at the end of the page", async ({
  page,
  server,
}) => {
  const { issue, dispose } = await longScene(server);
  // A window too low for the sidebar: the note floats over the page.
  await page.setViewportSize({ width: 1280, height: 600 });
  await signIn(page, ada);
  await page.goto(paths.time);
  const note = page
    .getByRole("status")
    .filter({ hasText: t("time.timer.runs-long-on", { issue: issue.key }) });
  await expect(note).toBeVisible();
  await page.locator("[data-part~='app-layout.main']").evaluate((main) => {
    main.scrollTop = main.scrollHeight;
  });
  const lastRow = page.locator("[data-part~='sheet.table']").last().locator("tr").last();
  await expect.poll(() => above(lastRow, page.locator("[data-part~='timer-notice']"))).toBe(true);
  await dispose();
});
