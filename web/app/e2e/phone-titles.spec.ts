import { paths } from "../src/shared/paths.ts";
import { ada, createAdmin } from "./support/accounts.ts";
import { slotAboveContent } from "./support/cards.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { layoutOf } from "./support/layout.ts";
import { inOrder } from "./support/sequence.ts";
import { partIn } from "./support/parts.ts";
import { boxOf } from "./support/geometry.ts";

// One title for each screen of a phone (UX §7.3; M5 exit R3): the top bar is the title, and the
// heading of the one card that is the whole page is for screen readers only. Checked over the
// pages, not one by one.

test.use({
  preparation: {
    run: async (server) => {
      await (await createAdmin(server)).dispose();
    },
  },
});

/** The narrowest screen a page is made for (WCAG 1.4.10). */
const NARROWEST_PHONE = { width: 320, height: 640 } as const;

const pages = [
  paths.projects,
  paths.appearance,
  paths.region,
  paths.startPage,
  paths.shortcuts,
  paths.security,
  paths.sessions,
  paths.themes,
  paths.notifications,
] as const;

test("ux_7_3 on a phone the heading of a page is not drawn a second time under the top bar (R3)", async ({
  page,
}) => {
  test.skip(layoutOf(page) !== "phone", "only a phone has the title in its top bar");
  await signIn(page, ada);
  await inOrder(
    pages.map((address) => async () => {
      await page.goto(address);
      const heading = page.getByRole("heading", { level: 1 }).first();
      await expect(heading).toBeAttached();
      // Not drawn: a heading for screen readers only is a point.
      expect((await boxOf(heading)).width, address).toBeLessThanOrEqual(1);
      await expect(partIn(page, "top-bar.title")).toBeVisible();
    }),
  );
});

test("ux_7_3 on a phone the first line of a card whose heading is hidden starts within the padding of the card (R3)", async ({
  page,
}) => {
  test.skip(layoutOf(page) !== "phone", "only a phone hides the heading");
  await signIn(page, ada);
  await inOrder(
    [paths.shortcuts, paths.appearance, paths.projects, paths.region].map((address) => async () => {
      await page.goto(address);
      await expect(page.getByRole("heading", { level: 1 })).toBeAttached();
      const { gap, padding } = await slotAboveContent(page);
      // The border and the rounding of the card, and nothing else: no row for the heading above the first line.
      expect(gap, address).toBeLessThanOrEqual(padding + 2);
    }),
  );
});

test("ux_7_3 on a phone a long title in the top bar wraps to a second line and is never cut (M9-F143)", async ({
  page,
}) => {
  test.skip(layoutOf(page) !== "phone", "only a phone has the title in its top bar");
  // The narrowest phone, where *Notification settings* has no room on one line beside *Back*.
  await page.setViewportSize(NARROWEST_PHONE);
  await signIn(page, ada);
  await inOrder(
    pages.map((address) => async () => {
      await page.goto(address);
      const title = partIn(page, "top-bar.title");
      await expect(title).toBeVisible();
      // Whole: no word runs out of the bar at its end, and no line is hidden under its foot (a pixel of rounding
      // of the height of a line is no line).
      const over = await title.evaluate((bar) => ({
        across: bar.scrollWidth - bar.clientWidth,
        down: bar.scrollHeight - bar.clientHeight,
      }));
      expect(over.across, address).toBeLessThanOrEqual(0);
      expect(over.down, address).toBeLessThanOrEqual(1);
    }),
  );
});
