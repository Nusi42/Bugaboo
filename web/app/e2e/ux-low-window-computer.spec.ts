import { t } from "@bugaboo/messages";

import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareManyWeb } from "./support/issues.ts";
import { projectIssuesAddress } from "../src/shared/paths.ts";

// A low window of a computer (UX §6.5, `bp-window-low`): a laptop of 1280 by 720 at 150 % gives the room over a list
// to its rows. The legend stands behind its button and the count and the time share one line.

test.use({ preparation: { run: (server) => prepareManyWeb(server, 30) } });

/** A screen of 1920 by 1080 at 150 %. */
const LAPTOP = { width: 1280, height: 720 } as const;

test("ux_wide a low window shows the legend behind its button and the lines over the list as one", async ({
  page,
}) => {
  await page.setViewportSize(LAPTOP);
  await signIn(page, ada);
  await page.goto(projectIssuesAddress("WEB"));
  await expect(page.locator("[data-part~='list-scroll'] [role=row]").nth(5)).toBeVisible();
  await expect(page.getByRole("button", { name: t("issues.legend-button") })).toBeVisible();
  await expect(page.locator("[data-part~='legend']")).toHaveCount(0);
  // The count of the list and the time of its project stand on one line.
  const tops = await page.evaluate(() => {
    const found = new Set<number>();
    for (const line of document.querySelectorAll("[data-part~='list-info'] > *")) {
      found.add(Math.round(line.getBoundingClientRect().top));
    }
    return found.size;
  });
  expect(tops).toBe(1);
});
