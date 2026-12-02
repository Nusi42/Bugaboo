import { type Page } from "@playwright/test";

import { openPlan } from "./support/demo-m8-common.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { twoFrames } from "./support/movement-record.ts";
import { sampleAdministrator } from "./support/sample.ts";

// A box that scrolls and cuts its last row at its edge fades that edge out while more lies below
// it, so the cut row reads as "more below" and not as something broken: the sections of the menu
// and the tray *Not scheduled yet* of the timeline. At the end of the list, and in a box that does
// not scroll, nothing fades.

test.use({ sample: true });

/** The window of the pictures of the front page, where the sections of the menu scroll. */
const README_WINDOW = { width: 1280, height: 800 } as const;
/** A window high enough that the sections of the menu fit and do not scroll. */
const TALL_WINDOW = { width: 1280, height: 1800 } as const;

const SECTIONS = "sidebar.middle";
const TRAY = "timeline-tray";

/** Whether the bottom edge of the box of `part` is faded out now, and whether the box scrolls. */
function edgeOf(page: Page, part: string): Promise<{ scrolls: boolean; faded: boolean }> {
  return page.evaluate((name) => {
    const box = document.querySelector(`[data-part~='${name}']`);
    const style = box === null ? undefined : getComputedStyle(box);
    const image = style?.maskImage ?? "none";
    // The mask is as long as the box and its fade: shown from its top, the fade is below the box.
    const position = style?.maskPosition ?? "";
    return {
      scrolls: box !== null && box.scrollHeight > box.clientHeight,
      faded: image !== "none" && !/^\S+ 0(%|px)?$/u.test(position.trim()),
    };
  }, part);
}

/** Scrolls the box of `part` to its end and waits two frames, so the scroll position drives its look. */
async function scrollToTheEnd(page: Page, part: string): Promise<void> {
  await page.evaluate((name) => {
    const box = document.querySelector(`[data-part~='${name}']`);
    box?.scrollTo({ top: box.scrollHeight });
  }, part);
  await twoFrames(page);
}

test("ux_06_the_sections_of_the_menu_fade_their_edge_only_while_more_lies_below", async ({
  page,
}) => {
  await page.setViewportSize(README_WINDOW);
  await signIn(page, sampleAdministrator());
  await expect.poll(() => edgeOf(page, SECTIONS)).toEqual({ scrolls: true, faded: true });
  await scrollToTheEnd(page, SECTIONS);
  await expect.poll(() => edgeOf(page, SECTIONS)).toEqual({ scrolls: true, faded: false });
  await page.setViewportSize(TALL_WINDOW);
  await expect.poll(() => edgeOf(page, SECTIONS)).toEqual({ scrolls: false, faded: false });
});

test("plan_14_the_tray_fades_its_edge_only_while_more_lies_below", async ({ page }) => {
  await page.setViewportSize(README_WINDOW);
  await signIn(page, sampleAdministrator());
  await openPlan(page, false);
  await expect.poll(() => edgeOf(page, TRAY)).toEqual({ scrolls: true, faded: true });
  await scrollToTheEnd(page, TRAY);
  await expect.poll(() => edgeOf(page, TRAY)).toEqual({ scrolls: true, faded: false });
});
