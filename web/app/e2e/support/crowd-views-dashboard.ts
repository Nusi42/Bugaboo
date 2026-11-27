import { t } from "@bugaboo/messages";
import { type Browser, expect, type Page } from "@playwright/test";

import { dashboardAddress } from "../../src/shared/places.ts";
import { ada, signInThroughApi, type ApiSession, type Instance } from "./accounts.ts";
import { signedInBrowser, type ScreenLook } from "./crowd-pages.ts";
import { viewIds, viewNames } from "./crowd-views.ts";
import { boxOnScreen, dashboardOf, startChange } from "./dashboards.ts";

// Two tabs of the maker change one dashboard at the same time (architecture §11, CFG-03): the
// change that came second is told, shows the other one and is made again, so nothing is lost. The
// rules are judged by `bb-load-check` (crates/bb-load-check/src/views.rs) and the test of the server
// `cfg_03_two_tabs_changing_one_dashboard_lose_nothing`.

/** Takes a box away in *Change* by its menu. */
async function removeBox(page: Page, title: string): Promise<void> {
  await page
    .getByRole("button", { name: t("common.actions-for", { name: title }), exact: true })
    .click();
  await page.getByRole("button", { name: t("dashboards.remove"), exact: true }).click();
}

/** The titles of the boxes of the dashboard of the scenes, as Ada reads them. */
async function titlesOf(api: ApiSession): Promise<readonly string[]> {
  return (await dashboardOf(api, viewIds.dashboard)).boxes.map((box) => box.title);
}

/** Two tabs of Ada change one dashboard: the one that came second is told, and nothing is lost. */
export async function twoTabsChangeOneDashboard(
  browser: Browser,
  server: Instance,
  look: ScreenLook,
): Promise<void> {
  const [first, second, third] = viewNames.boxes;
  const context = await signedInBrowser(browser, server, ada, look);
  const tabs = [await context.newPage(), await context.newPage()] as const;
  const api = await signInThroughApi(server, ada);
  await Promise.all(
    tabs.map(async (tab) => {
      await tab.goto(dashboardAddress(viewIds.dashboard));
      await expect(boxOnScreen(tab, third)).toBeVisible();
      await startChange(tab);
    }),
  );
  const [one, two] = tabs;
  // The second tab takes a box away; the first, which read the dashboard before, takes another.
  await removeBox(two, second);
  await expect.poll(() => titlesOf(api)).toEqual([first, third]);
  await removeBox(one, first);
  // It is told that somebody changed the dashboard, shows that change, and is tried again.
  await expect(one.getByText(t("dashboards.stale"), { exact: true })).toBeVisible();
  await expect(boxOnScreen(one, second)).toHaveCount(0);
  await removeBox(one, first);
  await expect.poll(() => titlesOf(api)).toEqual([third]);
  await Promise.all([api.dispose(), context.close()]);
}
