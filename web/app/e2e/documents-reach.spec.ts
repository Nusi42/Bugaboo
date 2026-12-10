import { t } from "@bugaboo/messages";
import { expect, type Locator } from "@playwright/test";

import { documentAddress } from "../src/shared/document-address.ts";
import { paths, projectAddress } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { addresses, handbook, prepareReach } from "./support/documents-reach-scene.ts";
import { DOCUMENTS_PROJECT, documentIds, documents } from "./support/documents.ts";
import { test } from "./support/fixtures.ts";
import { apiOf, signIn } from "./support/flows.ts";
import { layoutOf } from "./support/layout.ts";

// Reaching documents (CFG-05, CFG-03, UX §3.1): a pinned page, the two fixed blocks of *Home* above the boxes, and the pages of
// the open project in the sidebar.

test.use({ preparation: { run: prepareReach } });

/** The distance of a place from the top of the page. */
function top(place: Locator): Promise<number> {
  return place.evaluate((element) => element.getBoundingClientRect().top);
}

test("cfg_05 a phone pins a page from its head and finds it first in More", async ({ page }) => {
  test.skip(layoutOf(page) !== "phone", "only a phone has the sheet More");
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, addresses.handbook, handbook.name));
  // The button stands in the head of the page, under the top bar but not covered by it, at the top and when scrolled.
  await page.getByRole("button", { name: t("pins.pin"), exact: true }).click();
  await expect(page.getByRole("button", { name: t("pins.unpin"), exact: true })).toBeVisible();
  // The open page has its own bar; the sheet More is reached from a page of the project.
  await page.goto(projectAddress(DOCUMENTS_PROJECT));
  await page.getByRole("button", { name: t("shell.more"), exact: true }).click();
  const sheet = page.getByRole("dialog", { name: t("shell.more") });
  await expect(
    sheet
      .getByRole("region", { name: t("pins.heading") })
      .getByRole("link", { name: handbook.name, exact: true }),
  ).toBeVisible();
});

test("cfg_05 a pinned page stands in the sidebar and leaves it when it is hidden", async ({
  page,
  server,
}) => {
  test.skip(layoutOf(page) === "phone", "a phone has the sheet More, the test before");
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, addresses.handbook, handbook.name));
  await page.getByRole("button", { name: t("pins.pin"), exact: true }).click();
  const pinned = page.getByRole("region", { name: t("pins.heading") });
  await expect(pinned.getByRole("link", { name: handbook.name, exact: true })).toBeVisible();
  // Taking the page into the trash leaves the pin out without a word.
  const admin = apiOf(page, server);
  await admin.client.DELETE("/api/v1/projects/{project}/documents/{document}", {
    params: { path: { project: DOCUMENTS_PROJECT, document: addresses.handbook } },
  });
  await page.goto(projectAddress(DOCUMENTS_PROJECT));
  await expect(page.getByRole("region", { name: t("pins.heading") })).toHaveCount(0);
});

test("cfg_03 home shows mentions and recently opened above the boxes", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, documentIds.login, documents.login));
  await expect(
    page.getByRole("heading", { level: 1, name: documents.login }).first(),
  ).toBeVisible();
  await page.goto(paths.home);
  const mentions = page.getByRole("region", {
    name: t("notifications.filter.mentions"),
    exact: true,
  });
  const recent = page.getByRole("region", { name: t("home.recent"), exact: true });
  await expect(recent.getByRole("link", { name: documents.login, exact: true })).toBeVisible();
  const boxes = page.locator('[data-part="dashboard-grid"]');
  await expect(boxes).toBeVisible();
  const [mentionsTop, recentTop, boxesTop] = await Promise.all([
    top(mentions),
    top(recent),
    top(boxes),
  ]);
  expect(Math.max(mentionsTop, recentTop)).toBeLessThan(boxesTop);
});

test("ux_01 the pages of an opened project stand in the sidebar", async ({ page }) => {
  test.skip(layoutOf(page) === "phone", "a phone has the sheet More, not a sidebar");
  await signIn(page, ada);
  await page.goto(projectAddress(DOCUMENTS_PROJECT));
  const menu = page.getByRole("navigation", { name: t("shell.menu") });
  const names = [
    t("projects.overview-link"),
    t("issues.title"),
    t("releases.nav"),
    t("documents.nav"),
  ];
  await Promise.all(
    names.map((name) => expect(menu.getByRole("link", { name, exact: true })).toBeVisible()),
  );
  await menu.getByRole("link", { name: t("documents.nav"), exact: true }).click();
  await expect(page.getByRole("navigation", { name: t("documents.tree-label") })).toBeVisible();
});
