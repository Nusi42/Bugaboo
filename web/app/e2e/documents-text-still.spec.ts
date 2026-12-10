import type { Page } from "@playwright/test";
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
import { placesWithGapsWhile } from "./support/frames.ts";

// The text of a page stands where it is while the editor starts (UX §4.8, §6.4), on a computer and on a phone: the room
// of the toolbar, the page while the editor loads, and the editor with its toolbar all put its first line in one place.

test.use({ preparation: { run: prepareDocuments } });

/** The first block of the text in each of its forms: read, while the editor loads, and in the editor. */
const FIRST_BLOCK = [
  '[data-part="document-page.reading"] [data-part="markdown"] > :first-child',
  '[data-part="markdown.preview"] > :first-child',
].join(", ");

/**
 * Where the first line of the text stands, one entry for each change, from the first frame it is seen while `act`
 * opens the editor until the editor and its toolbar are drawn; `null` for a frame without it.
 */
async function topsWhileEditorStarts(
  page: Page,
  act: () => Promise<void>,
): Promise<readonly (number | null)[]> {
  const places = await placesWithGapsWhile(page, FIRST_BLOCK, async () => {
    await act();
    await expect(page.getByRole("toolbar", { name: t("documents.toolbar") })).toBeVisible();
  });
  const tops = places.map((place) => (place === null ? null : Math.round(place.y)));
  return tops.filter((top, index) => index === 0 || top !== tops[index - 1]);
}

test("doc_01 the text of a page stays while its editor starts", async ({ page }) => {
  await signIn(page, ada);
  await openDocument(page, "login");
  await expect(page.getByRole("heading", { name: "Known problems" })).toBeVisible();
  const tops = await topsWhileEditorStarts(page, async () => {
    await editButton(page).click();
    await expect(pageTextBox(page, documents.login)).toBeVisible();
  });
  expect(tops.some((top) => top !== null)).toBe(true);
  expect(tops).toHaveLength(1);
});

test("doc_06 the text of a ready-made page stands in one place from its first frame", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(paths.readyMadePages);
  const tops = await topsWhileEditorStarts(page, async () => {
    await page
      .getByRole("link", { name: t("documents.ready-made.edit-named", { name: readyMade.name }) })
      .click();
    await expect(pageTextBox(page, readyMade.name)).toBeVisible();
  });
  expect(tops.some((top) => top !== null)).toBe(true);
  expect(tops).toHaveLength(1);
});
