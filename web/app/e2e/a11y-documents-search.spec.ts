import { t } from "@bugaboo/messages";

import { paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { documents, prepareDocuments } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// The accessibility suite of *Search documents* (TEST-A11Y, DOC-05): the page of its own, empty and with hits, reached and
// used with the keyboard, in the four themes, on a computer and on a phone (the file is run for both).

test.use({ preparation: { run: prepareDocuments } });

test("a11y search documents, empty and with a hit", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.searchDocuments);
  const box = page.getByRole("searchbox", { name: t("documents.search-label"), exact: true });
  await expect(box).toBeVisible();
  await box.focus();
  await expectGoodInEveryLook(page);
  await page.keyboard.type(documents.checklist.toLowerCase());
  const hit = page.getByRole("link", { name: documents.checklist, exact: true });
  await expect(hit).toBeVisible();
  await expectGoodInEveryLook(page);
  await hit.focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("heading", { level: 1, name: documents.checklist }).first(),
  ).toBeVisible();
});
