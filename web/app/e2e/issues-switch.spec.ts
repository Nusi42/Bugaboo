import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import type { Page } from "@playwright/test";

import { issueAddress } from "../src/shared/paths.ts";
import { ada, signInThroughApi } from "./support/accounts.ts";
import { descriptionBox, saveDescriptionButton } from "./support/description.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareWeb, webIssues } from "./support/issues.ts";

// The description is edited under the lock of its own issue (ISS-17, ADR-0019): moving from issue to issue on the same
// page never carries the editor of one issue over to another, so a save lands on the issue that is open.

test.use({ preparation: { run: prepareWeb } });

/** Goes to another address inside the app, as a link of the app does, without loading the page again. */
async function goInside(page: Page, to: string): Promise<void> {
  await page.evaluate((address) => {
    history.pushState(null, "", address);
    dispatchEvent(new PopStateEvent("popstate"));
  }, to);
}

test("iss_17 an issue opened again after another saves its description into itself", async ({
  page,
  server,
}) => {
  await signIn(page, ada);
  // WEB-1, then WEB-2, then WEB-1 again: the second time WEB-1 is read already, so the page is kept as it is.
  await page.goto(issueAddress("WEB-1"));
  await expect(page.getByRole("heading", { name: webIssues.login })).toBeVisible();
  await goInside(page, issueAddress("WEB-2"));
  await expect(page.getByRole("heading", { name: webIssues.passkey })).toBeVisible();
  await goInside(page, issueAddress("WEB-1"));
  await expect(page.getByRole("heading", { name: webIssues.login })).toBeVisible();
  await page.getByRole("button", { name: t("issues.description.edit"), exact: true }).click();
  await descriptionBox(page).fill("Passkeys first.");
  await saveDescriptionButton(page).click();
  await expect(page.getByText("Passkeys first.")).toBeVisible();
  const admin = await signInThroughApi(server, ada);
  const descriptionOf = async (key: string) =>
    dataOf(await admin.client.GET("/api/v1/issues/{issue}", { params: { path: { issue: key } } }))
      .issue.description;
  expect(await descriptionOf("WEB-1")).toBe("Passkeys first.");
  expect([null, undefined, ""]).toContain(await descriptionOf("WEB-2"));
  await admin.dispose();
});
