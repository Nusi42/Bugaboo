import { t } from "@bugaboo/messages";

import { ada, bob } from "./support/accounts.ts";
import { documents, openDocument, pageTextBox, prepareDocuments } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { HEARTBEAT_WAIT_MS } from "./support/files.ts";
import { anotherBrowser, signIn } from "./support/flows.ts";

// A page is long text under its edit lock (DOC-07, ADR-0019, UX §4.8): a second person sees who is editing it and asks
// them to finish, as on an issue.

test.use({ preparation: { run: prepareDocuments } });

test("doc_07 a second person sees who is editing a page and asks them to finish", async ({
  page,
  browser,
  server,
}) => {
  const ben = await anotherBrowser(browser, server);
  await signIn(ben, bob);
  await openDocument(ben, "login");
  await ben.getByRole("button", { name: t("documents.edit"), exact: true }).click();
  await pageTextBox(ben, documents.login).click();
  await ben.keyboard.type("Ben is writing. ");
  await signIn(page, ada);
  await openDocument(page, "login");
  await page.getByRole("button", { name: t("documents.edit"), exact: true }).click();
  await page
    .getByRole("button", { name: t("editing.ask-to-finish", { name: bob.name }), exact: true })
    .click();
  // Ben's page sends a heartbeat every 15 seconds and shows the note that comes back.
  await expect(ben.getByText(t("issues.asked-to-finish", { name: ada.name }))).toBeVisible({
    timeout: HEARTBEAT_WAIT_MS,
  });
});
