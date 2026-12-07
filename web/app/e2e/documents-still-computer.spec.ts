import { t } from "@bugaboo/messages";

import { ada } from "./support/accounts.ts";
import { documents, openDocument, pageTextBox, prepareDocuments } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { expectStill, movementWhile, partLandmark } from "./support/movement.ts";

// Reading and editing are one page (UX §4.8, §6.4): opening the editor moves nothing but the text itself, neither the
// head of the page, nor its side, nor the tree.

test.use({ preparation: { run: prepareDocuments } });

test("doc_01 opening the editor moves nothing", async ({ page }) => {
  await signIn(page, ada);
  await openDocument(page, "login");
  await expect(page.getByRole("heading", { name: "Known problems" })).toBeVisible();
  const landmarks = [
    partLandmark("tree", "documents.tree"),
    partLandmark("side", "documents.side"),
    partLandmark("name", "document-head.name"),
    partLandmark("page", "documents.main"),
  ];
  const opening = await movementWhile(page, landmarks, async () => {
    await page.getByRole("button", { name: t("documents.edit"), exact: true }).click();
    await expect(pageTextBox(page, documents.login)).toBeVisible();
  });
  expectStill(opening);
});
