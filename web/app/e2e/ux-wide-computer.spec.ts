import { t } from "@bugaboo/messages";
import type { Page } from "@playwright/test";

import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareWeb } from "./support/issues.ts";
import { expectStill, movementWhile, partLandmark } from "./support/movement.ts";
import { readEverythingAgain } from "./support/read-again.ts";
import { paths, projectIssuesAddress } from "../src/shared/paths.ts";

// Room on a wide screen (UX §3.1): a work page takes the width of the window up to `size-page-work`, a settings page up
// to `size-page-settings`, a reading page keeps `size-page`; the board shares its width among its columns and the
// timeline gives its chart the room. The column has its width from the first frame and never widens after a read.

test.use({ preparation: { run: prepareWeb } });

/** The windows of the review: a screen of 1920 at 100, 125 and 150 %, and one of 2560 at 100 and 150 %. */
const windows = {
  full: { width: 1920, height: 1080 },
  at125: { width: 1536, height: 864 },
  at150: { width: 1280, height: 720 },
  wideAt150: { width: 1707, height: 960 },
  wide: { width: 2560, height: 1440 },
} as const;

/** The pixels of a token as the page has it. */
function tokenPixels(page: Page, name: string): Promise<number> {
  return page.evaluate((token) => {
    const probe = document.createElement("div");
    probe.style.width = `var(--${token})`;
    document.body.append(probe);
    const width = probe.getBoundingClientRect().width;
    probe.remove();
    return width;
  }, name);
}

/** The width of the column the page is drawn in, and the room the main column gives it (its width less the gutters). */
function columnAndRoom(page: Page): Promise<{ readonly column: number; readonly room: number }> {
  return page.evaluate(() => {
    const main = document.querySelector("[data-part~='app-layout.main']");
    const inner = document.querySelector("[data-part~='app-layout.inner']");
    if (main === null || inner === null) {
      return { column: 0, room: 0 };
    }
    const style = getComputedStyle(main);
    const room =
      main.clientWidth -
      Number(style.paddingLeft.replace("px", "")) -
      Number(style.paddingRight.replace("px", ""));
    return { column: inner.getBoundingClientRect().width, room };
  });
}

/** The attribute of the page that keeps every width the page column had, in the order they came. */
const WIDTHS = "data-column-widths";

/** Every width the page column had in a frame since the page started, kept by a script that runs before the app. */
async function watchColumnWidths(page: Page): Promise<void> {
  await page.addInitScript((attribute) => {
    const widths: number[] = [];
    const look = (): void => {
      const inner = document.querySelector("[data-part~='app-layout.inner']");
      const width = inner === null ? undefined : Math.round(inner.getBoundingClientRect().width);
      if (width !== undefined && widths.at(-1) !== width) {
        widths.push(width);
        document.documentElement.setAttribute(attribute, widths.join(" "));
      }
      requestAnimationFrame(look);
    };
    requestAnimationFrame(look);
  }, WIDTHS);
}

/** How many widths the page column had since the page started. */
async function columnWidths(page: Page): Promise<number> {
  const widths = await page.locator("html").getAttribute(WIDTHS);
  return new Set(widths?.split(" ")).size;
}

test("ux_wide a work page takes the room of the window up to its most", async ({ page }) => {
  await page.setViewportSize(windows.full);
  await signIn(page, ada);
  await page.goto(projectIssuesAddress("WEB"));
  await expect(page.locator("[data-part~='list-scroll']")).toBeVisible();
  const full = await columnAndRoom(page);
  // At 1920 the list has the whole room beside the sidebar: no empty side wider than the gutter.
  expect(full.column).toBeGreaterThan(1500);
  expect(Math.abs(full.column - full.room)).toBeLessThanOrEqual(1);
  await page.setViewportSize(windows.wide);
  const wide = await columnAndRoom(page);
  expect(wide.column).toBeLessThanOrEqual((await tokenPixels(page, "size-page-work")) + 0.5);
  expect(wide.column).toBeGreaterThan(full.column);
});

test("ux_wide a settings page is wider than a reading page and narrower than a work page", async ({
  page,
}) => {
  await page.setViewportSize(windows.wide);
  await signIn(page, ada);
  await page.goto(paths.fieldPermissions);
  await expect(page.locator("[data-part~='settings-frame']")).toBeVisible();
  const settings = await columnAndRoom(page);
  expect(settings.column).toBeCloseTo(await tokenPixels(page, "size-page-settings"), 0);
  // The AI guide is a reading page: its column stays at `size-page`, so its lines stay readable.
  await page.goto(paths.aiGuide);
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  const reading = await columnAndRoom(page);
  expect(reading.column).toBeCloseTo(await tokenPixels(page, "size-page"), 0);
});

for (const window of [windows.full, windows.wideAt150, windows.at125]) {
  test(`ux_wide the board shows every column without scrolling sideways at ${String(window.width)}`, async ({
    page,
  }) => {
    await page.setViewportSize(window);
    await signIn(page, ada);
    await page.goto(`${projectIssuesAddress("WEB")}?show=board`);
    const board = page.locator("[data-part~='board-scroll']");
    await expect(board).toBeVisible();
    expect(await board.evaluate((node) => node.scrollWidth - node.clientWidth)).toBeLessThanOrEqual(
      0,
    );
  });
}

test("ux_wide the timeline gives its chart the room", async ({ page }) => {
  await page.setViewportSize(windows.full);
  await signIn(page, ada);
  await page.goto(`${projectIssuesAddress("WEB")}?show=timeline`);
  const chart = page.locator("[data-part~='timeline-scroll']");
  await expect(chart).toBeVisible();
  expect(await chart.evaluate((node) => node.getBoundingClientRect().width)).toBeGreaterThanOrEqual(
    1000,
  );
});

for (const address of [
  projectIssuesAddress("WEB"),
  `${projectIssuesAddress("WEB")}?show=board`,
  `${projectIssuesAddress("WEB")}?show=timeline`,
  paths.home,
]) {
  test(`ux_01 the work page ${address} has its width from the first frame and never widens after a read`, async ({
    page,
  }) => {
    await page.setViewportSize(windows.full);
    await signIn(page, ada);
    await watchColumnWidths(page);
    await page.goto(address);
    await page.waitForLoadState("networkidle");
    expect(await columnWidths(page)).toBe(1);
    const read = await movementWhile(page, [partLandmark("column", "app-layout.inner")], () =>
      readEverythingAgain(page),
    );
    expectStill(read);
  });
}

test("ux_wide a form of a settings page is no wider than its column, and a table takes the whole topic", async ({
  page,
}) => {
  await page.setViewportSize(windows.wide);
  await signIn(page, ada);
  const most = await tokenPixels(page, "size-form-column");
  await page.goto(paths.appearance);
  const form = page.locator("[data-part~='settings-topic'] [data-part~='card']").first();
  await expect(form).toBeVisible();
  expect(await form.evaluate((node) => node.getBoundingClientRect().width)).toBeLessThanOrEqual(
    most + 0.5,
  );
  // A table opts out: the card of the matrix of field permissions is as wide as the topic.
  await page.goto(paths.fieldPermissions);
  const table = page
    .locator("[data-part~='settings-topic'] [data-part~='card']:has(table)")
    .first();
  await expect(table).toBeVisible();
  const [card, topic] = await Promise.all([
    table.evaluate((node) => node.getBoundingClientRect().width),
    page.locator("[data-part~='settings-topic']").evaluate((node) => {
      const style = getComputedStyle(node);
      return (
        node.clientWidth -
        Number(style.paddingLeft.replace("px", "")) -
        Number(style.paddingRight.replace("px", ""))
      );
    }),
  ]);
  expect(card).toBeGreaterThan(most);
  expect(topic - card).toBeLessThanOrEqual(1);
});

test("ux_wide the lines of the AI guide stay at a reading length at 2560", async ({ page }) => {
  await page.setViewportSize(windows.wide);
  await signIn(page, ada);
  await page.goto(paths.aiGuide);
  const text = page.locator("[data-part~='reading-text']");
  await expect(text.locator("[data-part~='markdown']")).toBeVisible();
  // `size-reading` is a length in the font of the text (75ch), so it is read where the text is.
  const [width, most] = await text.evaluate((node) => [
    node.getBoundingClientRect().width,
    Number(getComputedStyle(node).maxWidth.replace("px", "")),
  ]);
  expect(most).toBeGreaterThan(0);
  expect(width).toBeLessThanOrEqual(most + 0.5);
  // And the column of the page is wider than the text, so the rule, not the column, holds it.
  const column = await page
    .locator("[data-part~='app-layout.inner']")
    .evaluate((node) => node.getBoundingClientRect().width);
  expect(column).toBeGreaterThan(most);
});

test("ux_wide field permissions show every role without scrolling sideways at 1536", async ({
  page,
}) => {
  await page.setViewportSize(windows.at125);
  await signIn(page, ada);
  await page.goto(paths.fieldPermissions);
  const region = page.locator("[data-part~='access.scroll']");
  await expect(region).toBeVisible();
  expect(await region.evaluate((node) => node.scrollWidth - node.clientWidth)).toBeLessThanOrEqual(
    0,
  );
  await expect(page.getByText(t("access.scrolls"), { exact: true })).toHaveCount(0);
});
