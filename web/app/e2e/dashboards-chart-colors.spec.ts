import { type Locator } from "@playwright/test";

import { ada, signInThroughApi } from "./support/accounts.ts";
import { moveTo } from "./support/board.ts";
import { chooseTheme, themes } from "./support/checks.ts";
import { dashboardAddress, untilSearchFinds } from "./support/dashboard-issues.ts";
import { boxOnScreen, createDashboard } from "./support/dashboards.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareWeb } from "./support/issues.ts";
import { inOrder } from "./support/sequence.ts";

// The bars of a chart grouped by *Status group* or *Priority* take the color of their group or priority, the colors
// of the tint and the edge of a row, in each of the four themes (CFG-03, UX §4.2, R4 and R5); the name and the value
// stay beside every bar.

test.use({ preparation: { run: prepareWeb } });

const byGroup = "By status group";
const byPriority = "By priority";

/** The selector of the bars that carry one state. */
function withState(state: string): string {
  return `[data-part="chart-bar.fill"][data-state="${state}"]`;
}

/** The selector of the bars that carry none: the one color of the chart. */
const plainBar = '[data-part="chart-bar.fill"]:not([data-state])';

/** The bars of the groups: not started, in progress, done. */
const groupBars = [
  withState("group-not-started"),
  withState("group-in-progress"),
  withState("group-done"),
];

/** The bars of the priorities: Critical, High and the one color of the others. */
const priorityBars = [withState("priority-critical"), withState("priority-high"), plainBar];

/** The colors the bars of the selectors are painted with now, in the box. */
function fillsOf(within: Locator, selectors: readonly string[]): Promise<string[]> {
  return Promise.all(selectors.map((selector) => fillOf(within.locator(selector))));
}

/** The color a bar is painted with now. */
function fillOf(bar: Locator): Promise<string> {
  return bar.evaluate((element) => getComputedStyle(element).backgroundColor);
}

function box(title: string, by: string, row: number) {
  return {
    kind: "numbers-and-chart" as const,
    title,
    search_text: "project is WEB",
    by,
    shape: "bars" as const,
    column: 0,
    row,
    width: 12,
    height: 4,
  };
}

test("cfg_03 bars by status group and priority take their colours", async ({ page, server }) => {
  const admin = await signInThroughApi(server, ada);
  await moveTo(admin, "WEB-2", "in-progress", "high");
  await moveTo(admin, "WEB-3", "done", "critical");
  await untilSearchFinds(admin, "project is WEB", 3);
  const made = await createDashboard(admin, "Colours", [
    box(byGroup, "status group", 0),
    box(byPriority, "priority", 4),
  ]);
  await admin.dispose();
  await signIn(page, ada);
  await page.goto(dashboardAddress(made.id));
  const groups = boxOnScreen(page, byGroup);
  const priorities = boxOnScreen(page, byPriority);
  await expect(groups.locator('[data-part="chart-bar.fill"]')).toHaveCount(3);
  await expect(priorities.locator('[data-part="chart-bar.fill"]')).toHaveCount(3);
  await inOrder(
    themes.map((theme) => async () => {
      await chooseTheme(page, theme);
      const group = await fillsOf(groups, groupBars);
      const priority = await fillsOf(priorities, priorityBars);
      expect(new Set(group).size, `three groups in ${theme.id}`).toBe(3);
      expect(new Set(priority).size, `three priorities in ${theme.id}`).toBe(3);
    }),
  );
  // The name and the value stand beside every bar, whatever its color.
  await expect(groups.locator('[data-part="chart-bar.value"]')).toHaveText(["1", "1", "1"]);
});
