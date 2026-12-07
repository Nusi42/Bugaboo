import { t } from "@bugaboo/messages";

import { ada } from "./support/accounts.ts";
import { documents, openDocument, prepareDocuments, treeOf } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// On a tablet (UX §3.2, §4.8) the tree and the page stand side by side, and the side of the page is behind *Info*.

test.use({ preparation: { run: prepareDocuments } });

test("doc_01 a tablet keeps the side of a page behind info", async ({ page }) => {
  await signIn(page, ada);
  await openDocument(page, "login");
  await expect(treeOf(page)).toBeVisible();
  await expect(page.getByRole("heading", { name: documents.login, level: 1 })).toBeVisible();
  await expect(page.getByRole("heading", { name: t("documents.versions") })).toBeHidden();
  await page.getByRole("button", { name: t("documents.info"), exact: true }).click();
  const side = page.getByRole("dialog", {
    name: t("documents.info-of", { name: documents.login }),
  });
  await expect(side.getByRole("heading", { name: t("documents.versions") })).toBeVisible();
});
