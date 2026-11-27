import { dataOf, type Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { dashboardAddress } from "../src/shared/places.ts";
import { ada, type ApiSession } from "./support/accounts.ts";
import { createDashboard, dashboardOf, readyMadeTitle } from "./support/dashboards.ts";
import { test } from "./support/fixtures.ts";
import { apiOf, signIn } from "./support/flows.ts";
import { prepareReleases, releaseIds, releases } from "./support/releases.ts";

// The ready-made boxes ask only what they need (CFG-03, UX §4.10): *Progress of a release* a project
// and a release offered there, *Recent changes in this project* a project, by the pickers of a project
// and of a release; the box then reads only them.

test.use({ preparation: { run: prepareReleases } });

/** The project of the scene, as its picker names it. */
const website = /Website/u;

/** The search the server writes for a ready-made box with these answers. */
async function answeredSearch(
  api: ApiSession,
  which: Schema<"ReadyMade">,
  query: { readonly project: string; readonly release?: string },
): Promise<string | null | undefined> {
  const listed = dataOf(
    await api.client.GET("/api/v1/dashboards/ready-made-boxes", { params: { query } }),
  );
  return listed.boxes.find((each) => each.which === which)?.box.search_text;
}

/**
 * Opens *Add box* on a new dashboard of its maker; the ID of the dashboard and the choice of the
 * ready-made box `title`.
 */
async function openChoice(
  page: Page,
  api: ApiSession,
  title: string,
): Promise<{ readonly id: string; readonly choice: Locator }> {
  const made = await createDashboard(api, "Asked", []);
  await page.goto(dashboardAddress(made.id));
  await page.getByRole("button", { name: t("dashboards.add-box"), exact: true }).click();
  const choice = page
    .getByRole("dialog", { name: t("dashboards.add-box") })
    .getByRole("listitem")
    .filter({ has: page.getByRole("heading", { name: title, exact: true }) });
  return { id: made.id, choice };
}

test("cfg_03_progress_of_a_release_asks_a_project_and_a_release_and_reads_only_them", async ({
  page,
  server,
}) => {
  await signIn(page, ada);
  const api = apiOf(page, server);
  const title = await readyMadeTitle(api, "progress-of-a-release");
  const { id, choice } = await openChoice(page, api, title);
  const add = choice.getByRole("button", {
    name: t("dashboards.add-this", { title }),
    exact: true,
  });
  await add.click();
  // Asked first: nothing is added before the project and the release are chosen.
  await expect(add).toBeDisabled();
  await choice.getByLabel(t("projects.picker-search")).fill("Website");
  await choice.getByRole("radio", { name: website }).check();
  const name = t("dashboards.ask-release");
  await choice
    .getByRole("button", { name: t("releases.choose-one-for", { field: name }), exact: true })
    .click();
  await page
    .getByRole("button", { name: t("releases.choose-name", { name: releases.named }), exact: true })
    .click();
  await expect(choice.getByText(releases.named, { exact: true })).toBeVisible();
  await expect(add).toBeEnabled();
  await add.click();
  const expected = await answeredSearch(api, "progress-of-a-release", {
    project: "WEB",
    release: releaseIds.named,
  });
  expect(expected).toContain(releases.named);
  await expect
    .poll(async () => (await dashboardOf(api, id)).boxes.map((box) => box.search_text))
    .toEqual([expected]);
});

test("cfg_03_recent_changes_in_this_project_asks_only_a_project", async ({ page, server }) => {
  await signIn(page, ada);
  const api = apiOf(page, server);
  const title = await readyMadeTitle(api, "recent-changes-in-this-project");
  const { id, choice } = await openChoice(page, api, title);
  const add = choice.getByRole("button", {
    name: t("dashboards.add-this", { title }),
    exact: true,
  });
  await add.click();
  await choice.getByLabel(t("projects.picker-search")).fill("Website");
  await choice.getByRole("radio", { name: website }).check();
  // A project is all it asks: no release.
  await expect(choice.getByText(t("dashboards.ask-release"), { exact: true })).toHaveCount(0);
  await add.click();
  const expected = await answeredSearch(api, "recent-changes-in-this-project", { project: "WEB" });
  await expect
    .poll(async () => (await dashboardOf(api, id)).boxes.map((box) => box.search_text))
    .toEqual([expected]);
});
