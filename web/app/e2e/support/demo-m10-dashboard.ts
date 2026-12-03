import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { signInThroughApi } from "./accounts.ts";
import { closeTheSheet } from "./demo.ts";
import { ana, ben, good, type Instance, views, withoutATimer } from "./demo-m10-common.ts";
import { boxOnScreen, cornerOf, dragBy, readyMadeTitle, showAsTable } from "./dashboards.ts";
import { dashboardNamed, totalsMatchTheGroupedList } from "./demo-m10-totals.ts";
import { signIn, signOut } from "./flows.ts";
import { layoutOf } from "./layout.ts";
import { sampleProjectName } from "./sample.ts";

// Step 7 of the exit demo of M10 (`m10-exit-demo.spec.ts`): Ana builds a dashboard from ready-made boxes
// with their previews, places and resizes them and shares it with *Website*; Ben sees the same boxes
// with his own rights, and the totals of *Open bugs by priority* are those of the grouped list.

/** The dashboard Ana builds in the step: one of her own beside the one the sample made. */
export const builtName = "Bugs at a glance";

/** The ready-made boxes she adds, in order. */
const added = ["open-bugs-by-priority", "issues-by-status-group"] as const;

/** Opens *Create a dashboard*: in the sidebar of a computer, in *More* on a phone. */
async function createADashboard(page: Page): Promise<void> {
  let menu = page.getByRole("navigation", { name: t("shell.menu") });
  if (layoutOf(page) !== "computer") {
    await page.getByRole("button", { name: t("shell.more"), exact: true }).click();
    menu = page.getByRole("dialog", { name: t("shell.more") });
  }
  await menu.getByRole("button", { name: t("dashboards.create"), exact: true }).click();
  const window = page.getByRole("alertdialog", { name: t("dashboards.create") });
  await window.getByLabel(t("dashboards.name"), { exact: true }).fill(builtName);
  await window.getByRole("button", { name: t("dashboards.create-confirm"), exact: true }).click();
  await expect(page.getByRole("heading", { level: 1, name: builtName })).toBeVisible();
}

/** Adds a ready-made box from *Add box*, whose choice shows its preview. */
async function addBox(page: Page, title: string): Promise<void> {
  await page.getByRole("button", { name: t("dashboards.add-box"), exact: true }).click();
  const window = page.getByRole("dialog", { name: t("dashboards.add-box") });
  const choice = window.getByRole("listitem").filter({
    has: page.getByRole("heading", { name: title, exact: true }),
  });
  await expect(choice.getByRole("table", { includeHidden: true })).toHaveCount(1);
  await choice
    .getByRole("button", { name: t("dashboards.add-this", { title }), exact: true })
    .click();
  await expect(boxOnScreen(page, title)).toBeVisible();
}

/** Shares the dashboard that is open with the project of part 9. */
async function shareWithWebsite(page: Page): Promise<Locator> {
  await page.getByRole("button", { name: t("common.share"), exact: true }).click();
  const window = page.getByRole("dialog", { name: t("common.share-title", { name: builtName }) });
  const website = sampleProjectName(views.project);
  await window.getByText(website, { exact: true }).click();
  await expect(window.getByRole("checkbox", { name: website, checked: true })).toBeVisible();
  return window;
}

/** Step 7: Ana builds a dashboard from ready-made boxes and shares it; Ben sees it with his own rights. */
export async function anaBuildsADashboardAndSharesIt(page: Page, server: Instance): Promise<void> {
  const session = await signInThroughApi(server, ana());
  const titles = await Promise.all(added.map((which) => readyMadeTitle(session, which)));
  await session.dispose();
  const [bugs = "", groups = ""] = titles;
  await withoutATimer(server, ana());
  await signIn(page, ana());
  await createADashboard(page);
  await addBox(page, bugs);
  await addBox(page, groups);
  if (layoutOf(page) === "computer") {
    // The first box made a row higher by its corner.
    await dragBy(page, cornerOf(page, bugs), { columns: 0, rows: 1 });
  }
  await page.getByRole("button", { name: t("dashboards.done"), exact: true }).click();
  const window = await shareWithWebsite(page);
  await good(page, "07-ana-shares-her-dashboard");
  await page.keyboard.press("Escape");
  await expect(window).toBeHidden();
  await closeTheSheet(page);
  const address = page.url();
  await signOut(page);
  await withoutATimer(server, ben());
  await signIn(page, ben());
  await page.goto(address);
  await expect(boxOnScreen(page, groups)).toBeVisible();
  const box = boxOnScreen(page, bugs);
  await showAsTable(box);
  await good(page, "07-ben-sees-the-same-boxes");
  // Shared with *Website* alone, the dashboard reads its boxes in *Website*.
  await totalsMatchTheGroupedList(
    page,
    box,
    await dashboardNamed(server, ben(), address, bugs),
    views.project,
  );
}
