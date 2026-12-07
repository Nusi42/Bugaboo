import { t } from "@bugaboo/messages";

import { paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { handbook, handbookWord, prepareReach } from "./support/documents-reach-scene.ts";
import { documents } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes, inFourThemesAsWindow } from "./support/four-themes.ts";
import { ask, list } from "./support/quick-search.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// Finding documents in the four themes (DOC-05): *Search documents* and quick search with a document. Only taken when
// `BB_SCREENSHOT_DIR` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/reach";

test.use({ preparation: { run: prepareReach } });

test("Search documents and quick search", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.searchDocuments);
  await page
    .getByRole("searchbox", { name: t("documents.search-label"), exact: true })
    .fill(handbookWord);
  await expect(page.getByRole("link", { name: handbook.name, exact: true })).toBeVisible();
  await inFourThemes(page, "search-documents", MILESTONE);
  await page.goto(paths.home);
  await expect(page.getByRole("region", { name: t("home.recent"), exact: true })).toBeVisible();
  await ask(page, "checklist");
  await expect(
    list(page).getByRole("option", { name: new RegExp(documents.checklist, "u") }),
  ).toBeVisible();
  await inFourThemes(page, "quick-search-documents", MILESTONE);
});

test("Search documents on a phone", async ({ page }, testInfo) => {
  test.skip(testInfo.project.name !== "phone", "the computer has its own pictures");
  await signIn(page, ada);
  await page.goto(paths.searchDocuments);
  await page
    .getByRole("searchbox", { name: t("documents.search-label"), exact: true })
    .fill(handbookWord);
  await expect(page.getByRole("link", { name: handbook.name, exact: true })).toBeVisible();
  await inFourThemesAsWindow(page, "search-documents-phone", MILESTONE);
});
