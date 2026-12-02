import type { Page } from "@playwright/test";

import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { partIn } from "./support/parts.ts";
import { chart, openPlan, prepareTimeline } from "./support/timeline.ts";

// The chart of the timeline with fewer rows than its box holds (UX §4.7): the weekends, the Today
// line and the column of the names reach the bottom of the box, so the empty part under the rows
// is not taken for a chart that is cut off.

test.use({ preparation: { run: prepareTimeline } });

/** A screen high enough that the box of the chart holds more rows than the scene has. */
const TALL = { width: 1280, height: 1600 } as const;

/** How far a line may end above the inner bottom of the box, in pixels (rounding of the layout). */
const ROUNDING = 1;

/** The parts drawn behind the rows whose bottoms are measured. */
const BEHIND = ["timeline-today", "timeline-shade", "timeline-names"] as const;

/** What is measured: the inner bottom of the box of the chart, the bottom of its last row and of each part behind. */
interface Bottoms {
  readonly inner: number;
  readonly lastRow: number;
  readonly behind: readonly number[];
}

/** The inner bottom of the box of the chart, the bottom of its last row, and the bottoms of the parts behind the rows. */
function bottoms(page: Page): Promise<Bottoms> {
  return page.evaluate((names) => {
    const box = document.querySelector("[data-part~='timeline-scroll']");
    const top = box?.getBoundingClientRect().top ?? 0;
    const inner = top + (box?.clientTop ?? 0) + (box?.clientHeight ?? 0);
    let lastRow = 0;
    for (const row of document.querySelectorAll("[data-part~='timeline-row']")) {
      lastRow = Math.max(lastRow, row.getBoundingClientRect().bottom);
    }
    const behind = names.map(
      (name) =>
        document.querySelector(`[data-part~='${name}']`)?.getBoundingClientRect().bottom ?? 0,
    );
    return { inner, lastRow, behind };
  }, BEHIND);
}

test("plan_01_the_lines_behind_the_rows_reach_the_bottom_of_a_chart_with_few_rows", async ({
  page,
}) => {
  await page.setViewportSize(TALL);
  await signIn(page, ada);
  await openPlan(page);
  await expect(chart(page)).toBeVisible();
  await expect(partIn(page, "timeline-today")).toBeVisible();
  await expect(partIn(page, "timeline-shade").first()).toBeVisible();
  const measured = await bottoms(page);
  // The scene has fewer rows than the box holds: there is room under the last row.
  expect(measured.lastRow).toBeLessThan(measured.inner - ROUNDING);
  // Each part behind the rows, in the order of `BEHIND`, reaches the bottom of the box.
  expect(measured.behind.map((bottom) => bottom >= measured.inner - ROUNDING)).toEqual(
    BEHIND.map(() => true),
  );
});
