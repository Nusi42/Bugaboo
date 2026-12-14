import { t } from "@bugaboo/messages";

import { paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import {
  handbook,
  handbookWord,
  manyWord,
  pdf,
  prepareHits,
  searchBox,
  TEXT_READ_WAIT_MS,
} from "./support/documents-reach-scene.ts";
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

test.use({ preparation: { run: prepareHits } });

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
  await inFourThemesAsWindow(page, "search-documents-window", MILESTONE);
});

test("Search documents with a folder path, a file, Show more and no hit", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.searchDocuments);
  await searchBox(page).fill(manyWord);
  const more = page.getByRole("button", { name: t("documents.search-more"), exact: true });
  await expect(more).toBeVisible();
  await inFourThemes(page, "search-documents-many", MILESTONE);
  await searchBox(page).fill("kick-off");
  await expect(page.getByText("WEB / Meetings / 2026")).toBeVisible();
  await inFourThemes(page, "search-documents-path", MILESTONE);
  await searchBox(page).fill(pdf.word);
  await expect(page.getByRole("link", { name: pdf.name, exact: true })).toBeVisible({
    timeout: TEXT_READ_WAIT_MS,
  });
  await inFourThemes(page, "search-documents-file", MILESTONE);
  await searchBox(page).fill("nothing-like-this");
  await expect(page.getByText(t("documents.search-nothing"))).toBeVisible();
  await inFourThemes(page, "search-documents-nothing", MILESTONE);
});
