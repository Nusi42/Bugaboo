import { ada } from "./support/accounts.ts";
import {
  documents,
  editButton,
  openDocument,
  pageTextBox,
  prepareDocuments,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { expectStill, movementWhile, partLandmark } from "./support/movement.ts";

// Reading and editing are one page on a phone too (UX §4.8, §3.3, §6.4): *Edit* in the bar opens the editor where the
// text stands, and the text does not move.

test.use({ preparation: { run: prepareDocuments } });

test("doc_01 opening the editor on a phone moves nothing", async ({ page }) => {
  await signIn(page, ada);
  await openDocument(page, "login");
  await expect(page.getByRole("heading", { name: "Known problems" })).toBeVisible();
  const landmarks = [
    partLandmark("head", "document-head.line"),
    partLandmark("page", "documents.main"),
  ];
  const opening = await movementWhile(page, landmarks, async () => {
    await editButton(page).click();
    await expect(pageTextBox(page, documents.login)).toBeVisible();
  });
  expectStill(opening);
});
