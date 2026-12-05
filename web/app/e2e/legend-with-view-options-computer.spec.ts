import { t } from "@bugaboo/messages";
import type { Locator, Page } from "@playwright/test";

import { ada, createAdmin } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { boxOf } from "./support/geometry.ts";
import { createIssue, createProjectWithIssue } from "./support/issues.ts";
import { signIn } from "./support/flows.ts";
import { projectIssuesAddress } from "../src/shared/paths.ts";
import { chooseShowAs, openSearch, showAsGroup } from "./support/search-bar.ts";

// The legend of the colors stands at the end of the row of the view options, under the search bar (UX §4.3): in the
// same row box as *Show as*, on its line where the line has room, and wrapping under the options as a whole where it
// has none. It never lies over the options and is never cut.

test.use({
  preparation: {
    run: async (server) => {
      const admin = await createAdmin(server);
      await createProjectWithIssue(admin, "WEB", "Website");
      // Enough cards to fill a column past the window: the row of the board's tools must keep its height then.
      await Promise.all(
        Array.from({ length: 14 }, (_, n) => createIssue(admin, "WEB", `Card ${String(n + 1)}`)),
      );
      await admin.dispose();
    },
  },
});

const windows = [
  { width: 1280, height: 800 },
  { width: 1920, height: 1080 },
] as const;

const views = [
  "timeline.show-as-list",
  "board.show-as-board",
  "timeline.show-as-timeline",
  "calendar.show-as-calendar",
] as const;

interface Rect {
  readonly left: number;
  readonly right: number;
  readonly top: number;
  readonly bottom: number;
}

interface Found {
  readonly legend: Rect;
  readonly row: Rect;
  readonly showAs: Rect;
  readonly others: readonly Rect[];
  readonly itemTops: readonly number[];
}

/** What the legend and its row stand on, as the browser lays them out. */
async function measure(page: Page): Promise<Found> {
  const legend = page.getByRole("list", { name: t("issues.legend"), exact: true });
  await expect(legend).toBeVisible();
  return legend.evaluate((node) => {
    const row = node.parentElement;
    const showAs = row?.querySelector(":scope > [data-part='show-as']") ?? null;
    if (row === null || showAs === null) {
      throw new TypeError("The legend does not stand in the row of Show as.");
    }
    const others: Rect[] = [];
    // *Show as* has no box of its own (`display: contents`): its group is what stands in the row.
    const group = showAs.children[0];
    if (group === undefined) {
      throw new TypeError("Show as has no group.");
    }
    for (const child of row.children) {
      const parts = getComputedStyle(child).display === "contents" ? [...child.children] : [child];
      for (const part of parts) {
        const { left, right, top, bottom } = part.getBoundingClientRect();
        others.push({ left, right, top, bottom });
      }
    }
    const boxes: Rect[] = [];
    for (const element of [node, row, group]) {
      const { left, right, top, bottom } = element.getBoundingClientRect();
      boxes.push({ left, right, top, bottom });
    }
    const itemTops: number[] = [];
    for (const item of node.children) {
      itemTops.push(Math.round(item.getBoundingClientRect().top));
    }
    const [mine, rowBox, groupBox] = boxes;
    if (mine === undefined || rowBox === undefined || groupBox === undefined) {
      throw new TypeError("A box is missing.");
    }
    return {
      legend: mine,
      row: rowBox,
      showAs: groupBox,
      others: others.filter((other) => other.left !== mine.left || other.top !== mine.top),
      itemTops,
    };
  });
}

/** Whether two boxes share some area. */
function overlap(a: Rect, b: Rect): boolean {
  return a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
}

for (const size of windows) {
  for (const view of views) {
    test(`ux_4_3 the legend stands in the row of Show as at ${size.width} by ${size.height}, in the view ${view}`, async ({
      page,
    }) => {
      await page.setViewportSize(size);
      await openSearch(page, "", ada);
      await chooseShowAs(page, t(view));
      await expect(showAsGroup(page)).toBeVisible();
      const found = await measure(page);
      // Inside its row, never cut by it, and at its end.
      expect(found.legend.top).toBeGreaterThanOrEqual(found.row.top - 1);
      expect(found.legend.bottom).toBeLessThanOrEqual(found.row.bottom + 1);
      expect(found.legend.left).toBeGreaterThanOrEqual(found.row.left - 1);
      expect(Math.abs(found.legend.right - found.row.right)).toBeLessThanOrEqual(1);
      // On the line of Show as or under it, never over any option.
      expect(found.legend.top).toBeGreaterThanOrEqual(found.showAs.top - 1);
      expect(found.others.filter((other) => overlap(found.legend, other))).toEqual([]);
    });
  }
}

// A list and a calendar have room for the five items on one line, wherever the legend stands.
for (const size of windows) {
  for (const view of ["timeline.show-as-list", "calendar.show-as-calendar"] as const) {
    test(`ux_4_3 the legend wraps as a whole at ${size.width} by ${size.height}, in the view ${view}`, async ({
      page,
    }) => {
      await page.setViewportSize(size);
      await openSearch(page, "", ada);
      await chooseShowAs(page, t(view));
      const found = await measure(page);
      expect(new Set(found.itemTops).size).toBe(1);
    });
  }
}

test("ux_4_3 the legend of a list stands on the line of Show as in a wide window", async ({
  page,
}) => {
  await page.setViewportSize(windows[1]);
  await openSearch(page, "", ada);
  const found = await measure(page);
  expect(found.legend.top).toBeLessThan(found.showAs.bottom);
  expect(found.legend.bottom).toBeGreaterThan(found.showAs.top);
});

/** The one legend of the page. */
function legendOf(page: Page): Locator {
  return page.getByRole("list", { name: t("issues.legend"), exact: true });
}

test("ux_4_3 the page has one legend and no row of its own for it", async ({ page }) => {
  await page.setViewportSize(windows[0]);
  await openSearch(page, "", ada);
  await expect(legendOf(page)).toHaveCount(1);
  await expect(page.locator("[data-part~='list-toolbar']")).toHaveCount(0);
});

// The calendar of a project keeps its legend in the row above, at the end of the line of *New issue*: the head has the
// lines it always had (the drop test of the calendar guards the month in a window of 800).
for (const size of windows) {
  test(`ux_4_3 the legend of a project's calendar stays in the toolbar row at ${size.width} by ${size.height}`, async ({
    page,
  }) => {
    await page.setViewportSize(size);
    await signIn(page, ada);
    await page.goto(projectIssuesAddress("WEB"));
    await chooseShowAs(page, t("calendar.show-as-calendar"));
    const legend = legendOf(page);
    await expect(legend).toBeVisible();
    await expect(page.locator("[data-part~='calendar-tools'] [data-part='legend']")).toHaveCount(0);
    const newIssue = page.getByRole("button", { name: t("issues.new"), exact: true });
    const box = await boxOf(legend);
    const first = await boxOf(newIssue);
    expect(Math.abs(box.y - first.y)).toBeLessThanOrEqual(20);
  });
}
