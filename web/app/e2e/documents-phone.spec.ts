import { t } from "@bugaboo/messages";

import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import {
  DOCUMENTS_PROJECT,
  documents,
  openFolder,
  prepareDocuments,
  rowLink,
  treeOf,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { partIn } from "./support/parts.ts";

// On a phone (UX §3.3, §4.8) the folders are the first screen; a page opens full screen with the bar Edit · Info ·
// Follow · More, and *Info* is a sheet with its related issues, details and versions.

test.use({ preparation: { run: prepareDocuments } });

test("doc_01 the phone shows the folders first and the page full screen", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
  await expect(treeOf(page)).toBeVisible();
  // The bar names the documents as the heading of a computer does.
  await expect(partIn(page.getByRole("banner"), "top-bar.title")).toHaveText(
    t("documents.page-title", { project: "Website" }),
  );
  await openFolder(page, documents.specs);
  await rowLink(page, documents.login).click();
  await expect(page.getByRole("heading", { name: documents.login, level: 1 })).toBeVisible();
  // Full screen: the tree is gone.
  await expect(treeOf(page)).toBeHidden();
  const bar = page.getByRole("region", {
    name: t("documents.info-of", { name: documents.login }),
  });
  await expect(bar.getByRole("button", { name: t("documents.edit") })).toBeVisible();
  await bar.getByRole("button", { name: t("documents.info") }).click();
  const sheet = page.getByRole("dialog", {
    name: t("documents.info-of", { name: documents.login }),
  });
  await expect(sheet.getByRole("heading", { name: t("documents.related-issues") })).toBeVisible();
  await expect(sheet.getByRole("heading", { name: t("documents.versions") })).toBeVisible();
});
