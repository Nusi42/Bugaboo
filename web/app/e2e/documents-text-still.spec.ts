import { t } from "@bugaboo/messages";

import { paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import {
  documents,
  editButton,
  openDocument,
  pageTextBox,
  prepareDocuments,
  readyMade,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { textTopsWhile } from "./support/text-still.ts";

// The text of a page stands where it is while the editor starts (UX §4.8, §6.4), on a computer and on a phone: the room
// of the toolbar, the page while the editor loads, and the editor with its toolbar all put its first line in one place.

test.use({ preparation: { run: prepareDocuments } });

test("doc_01 the text of a page stays while its editor starts", async ({ page }) => {
  await signIn(page, ada);
  await openDocument(page, "login");
  await expect(page.getByRole("heading", { name: "Known problems" })).toBeVisible();
  const tops = await textTopsWhile(page, async () => {
    await editButton(page).click();
    await expect(pageTextBox(page, documents.login)).toBeVisible();
  });
  expect(tops).toHaveLength(1);
});

test("doc_06 the text of a ready-made page stands in one place from its first frame", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(paths.readyMadePages);
  const tops = await textTopsWhile(page, async () => {
    await page
      .getByRole("link", { name: t("documents.ready-made.edit-named", { name: readyMade.name }) })
      .click();
    await expect(pageTextBox(page, readyMade.name)).toBeVisible();
  });
  expect(tops).toHaveLength(1);
});
