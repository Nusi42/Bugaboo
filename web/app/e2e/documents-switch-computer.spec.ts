import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";

import { ada, signInThroughApi } from "./support/accounts.ts";
import {
  DOCUMENTS_PROJECT,
  documentIds,
  documents,
  editButton,
  openDocument,
  pageTextBox,
  prepareDocuments,
  rowLink,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// A page is edited under its own lock (DOC-07, ADR-0019): moving from page to page in the tree never carries the
// editor of one page over to another, so a save lands on the page that is open.

test.use({ preparation: { run: prepareDocuments } });

test("doc_07 a page opened again after another saves into itself and not into the other", async ({
  page,
  server,
}) => {
  await signIn(page, ada);
  // *Login flow*, then *Release checklist*, then *Login flow* again: the second time it is read already, so the page
  // is kept as it is.
  await openDocument(page, "login");
  await expect(page.getByRole("heading", { name: documents.login, level: 1 })).toBeVisible();
  await rowLink(page, documents.checklist).click();
  await expect(page.getByRole("heading", { name: documents.checklist, level: 1 })).toBeVisible();
  await rowLink(page, documents.login).click();
  await expect(page.getByRole("heading", { name: documents.login, level: 1 })).toBeVisible();
  await editButton(page).click();
  await pageTextBox(page, documents.login).click();
  await page.keyboard.type("Ship it.");
  await page
    .getByRole("button", { name: t("common.save"), exact: true })
    .first()
    .click();
  await page
    .getByRole("dialog", { name: t("documents.save-title", { name: documents.login }) })
    .getByRole("button", { name: t("common.save"), exact: true })
    .click();
  await expect(page.getByText("Ship it.")).toBeVisible();
  const admin = await signInThroughApi(server, ada);
  const textOf = async (id: string) =>
    dataOf(
      await admin.client.GET("/api/v1/projects/{project}/documents/{document}", {
        params: { path: { project: DOCUMENTS_PROJECT, document: id } },
      }),
    ).page?.text;
  expect(await textOf(documentIds.login)).toContain("Ship it.");
  expect(await textOf(documentIds.checklist)).toBe("");
  await admin.dispose();
});
