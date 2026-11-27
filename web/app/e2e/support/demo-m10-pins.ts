import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { closeTheSheet } from "./demo.ts";
import { builtName } from "./demo-m10-dashboard.ts";
import { ana, good, type Instance, views, withoutATimer } from "./demo-m10-common.ts";
import { dashboardAddressNamed } from "./demo-m10-totals.ts";
import { signIn } from "./flows.ts";
import { layoutOf } from "./layout.ts";

// Step 8 of the exit demo of M10 (`m10-exit-demo.spec.ts`): Ana's board and her dashboard stand under
// *Pinned*, in her order: in the sidebar of a computer, first in *More* on a phone. She pins the
// dashboard she built in step 7 from its page, and it comes after them.

/** Where *Pinned* is: the section of the sidebar, or the first section of the sheet *More* of a phone, opened. */
async function pinnedOn(page: Page): Promise<Locator> {
  if (layoutOf(page) === "computer") {
    return page.getByRole("region", { name: t("pins.heading") });
  }
  await page.getByRole("button", { name: t("shell.more"), exact: true }).click();
  const sheet = page.getByRole("dialog", { name: t("shell.more") });
  await expect(sheet.getByRole("heading", { level: 3 }).first()).toHaveText(t("pins.heading"));
  return sheet.getByRole("region", { name: t("pins.heading") });
}

/** The names of the pins, in the order *Pinned* shows them. */
async function pinNames(page: Page, names: readonly string[]): Promise<void> {
  const pinned = await pinnedOn(page);
  const links = pinned.getByRole("link").filter({ hasText: new RegExp(names.join("|"), "u") });
  await expect(links).toHaveText([...names]);
}

/** Step 8: Ana's board and dashboard stand under *Pinned* in her order, and a third pin follows them. */
export async function anaPinsHerBoardAndHerDashboard(page: Page, server: Instance): Promise<void> {
  await withoutATimer(server, ana());
  await signIn(page, ana());
  const sample = [views.board.name, views.dashboard.name];
  await pinNames(page, sample);
  await good(page, "08-pinned");
  // The dashboard of step 7, pinned from its page, comes after them.
  await closeTheSheet(page);
  await page.goto(await dashboardAddressNamed(server, ana(), builtName));
  await expect(page.getByRole("heading", { level: 1, name: builtName })).toBeVisible();
  await page.getByRole("button", { name: t("pins.pin"), exact: true }).click();
  await expect(page.getByRole("button", { name: t("pins.unpin"), exact: true })).toBeVisible();
  await pinNames(page, [...sample, builtName]);
  await good(page, "08-pinned-in-her-order");
}
