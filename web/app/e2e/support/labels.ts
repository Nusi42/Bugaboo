import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { signedInAdmin } from "./access.ts";
import { type ApiSession } from "./api.ts";
import { layoutOf } from "./layout.ts";
import { type Instance } from "./server.ts";
import { projectIssuesAddress } from "../../src/shared/paths.ts";
import { tickIssue } from "./list-look.ts";

/** Makes a label through the API and returns its ID. */
export async function createLabel(admin: ApiSession, name: string): Promise<string> {
  return dataOf(await admin.client.POST("/api/v1/labels", { body: { name } })).id;
}

/** Opens the details of the issue where they sit behind *All details* (a smaller screen). */
export async function showDetails(page: Page): Promise<void> {
  if (layoutOf(page) !== "computer") {
    await page.getByRole("button", { name: t("issues.all-details"), exact: true }).click();
  }
}

/** The names of the labels an issue has, as the API says it. */
export async function labelNamesOf(admin: ApiSession, issue: string): Promise<string[]> {
  const labelsAndTags = dataOf(
    await admin.client.GET("/api/v1/issues/{issue}/labels-and-tags", {
      params: { path: { issue } },
    }),
  );
  return (labelsAndTags.labels ?? []).map((label) => label.name);
}

/** Opens the list of the project WEB and ticks its first two issues. */
export async function tickTwo(page: Page): Promise<void> {
  await page.goto(projectIssuesAddress("WEB"));
  await tickIssue(page, "WEB-1");
  // The bar of the ticked issues shifts the rows on a phone: the second box is ticked once it stands still.
  await expect(
    page.getByRole("status").filter({ hasText: t("issues.selected", { count: 1 }) }),
  ).toBeVisible();
  await tickIssue(page, "WEB-2");
  await expect(
    page.getByRole("status").filter({ hasText: t("issues.selected", { count: 2 }) }),
  ).toBeVisible();
}

/** Adds a tag to an issue in the row of *Tags*: *Add tag* opens the box, the name is typed, *Add tag* adds it. */
export async function addTag(within: Page | Locator, name: string): Promise<void> {
  const add = within.getByRole("button", { name: t("labels.add-tag-button"), exact: true });
  await add.click();
  await within.getByLabel(t("labels.add-tag"), { exact: true }).fill(name);
  await add.click();
}

/** Puts the label with the ID `label` on an issue, as an administrator does through the API. */
export async function labelIssue(admin: ApiSession, issue: string, label: string): Promise<void> {
  dataOf(
    await admin.client.POST("/api/v1/issues/{issue}/labels", {
      params: { path: { issue } },
      body: { label },
    }),
  );
}

/** Puts a tag on an issue, which makes the tag, as an administrator does through the API. */
export async function tagIssue(admin: ApiSession, issue: string, name: string): Promise<void> {
  dataOf(
    await admin.client.POST("/api/v1/issues/{issue}/tags", {
      params: { path: { issue } },
      body: { name },
    }),
  );
}

/** Makes a label and puts it on an issue, signed in as an administrator for it. */
export async function putNewLabelOn(server: Instance, issue: string, name: string): Promise<void> {
  const admin = await signedInAdmin(server);
  await labelIssue(admin, issue, await createLabel(admin, name));
  await admin.dispose();
}

/** Puts a tag on an issue, signed in as an administrator for it. */
export async function putTagOn(server: Instance, issue: string, name: string): Promise<void> {
  const admin = await signedInAdmin(server);
  await tagIssue(admin, issue, name);
  await admin.dispose();
}
