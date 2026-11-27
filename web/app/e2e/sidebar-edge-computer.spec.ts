import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";

import { paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { apiOf, signIn } from "./support/flows.ts";
import { prepareWeb } from "./support/issues.ts";
import { partIn } from "./support/parts.ts";
import { inOrder } from "./support/sequence.ts";

// The box of the sections of the sidebar on a computer (UX §3.1, §6.5): it is the one box of the menu that scrolls, and
// where more of it follows below or above it says so with the shadow every box that scrolls has, so a heading at its
// edge is never read as a section with nothing in it.

test.use({ preparation: { run: prepareWeb } });

/** More saved searches than the box of the sections has room for beside the menu. */
const SEARCHES = 16;

test("ux_06_the_sections_of_the_sidebar_show_a_shadow_where_more_follows", async ({
  page,
  server,
}) => {
  await signIn(page, ada);
  const api = apiOf(page, server);
  await inOrder(
    Array.from({ length: SEARCHES }, (_, number) => async () => {
      dataOf(
        await api.client.POST("/api/v1/saved-searches", {
          body: { name: `Edge ${String(number + 1)}`, search_text: "project is WEB" },
        }),
      );
    }),
  );
  await page.goto(paths.home);
  await expect(page.getByRole("link", { name: `Edge ${String(SEARCHES)}` })).toBeAttached();
  await expect(page.getByText(t("search.saved-heading"), { exact: true }).first()).toBeVisible();
  const box = partIn(page, "sidebar.middle");
  const sizes = await box.evaluate((node) => ({
    high: node.scrollHeight,
    room: node.clientHeight,
  }));
  expect(sizes.high).toBeGreaterThan(sizes.room);
  // The scroll position drives the shadows: at the top only the end has one, at the end only the top.
  const opacityOf = (end: "before" | "after") =>
    box.evaluate((node, which) => Number(getComputedStyle(node, `::${which}`).opacity), end);
  await expect.poll(() => opacityOf("before")).toBe(0);
  await expect.poll(() => opacityOf("after")).toBeGreaterThan(0);
  await box.evaluate((node) => {
    node.scrollTop = node.scrollHeight;
  });
  await expect.poll(() => opacityOf("before")).toBeGreaterThan(0);
  await expect.poll(() => opacityOf("after")).toBe(0);
});
