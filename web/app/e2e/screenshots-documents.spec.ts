import { t } from "@bugaboo/messages";

import { addressInProject, filled, issueAddress, paths, routeParam } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import {
  DOCUMENTS_PROJECT,
  documents,
  editButton,
  openDocument,
  openFolder,
  prepareDocuments,
  readyMade,
  showInfo,
  treeOf,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes, inFourThemesAsWindow } from "./support/four-themes.ts";
import { layoutOf } from "./support/layout.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// The documents in the four themes on a computer and a phone (DOC-01, DOC-04, DOC-06, UX §4.8, §4.4): the tree, a page
// read and edited with its side, New page, Move to …, the Documents of an issue and the ready-made pages. Only taken
// when `BB_SCREENSHOT_DIR` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/documents";

test.use({ preparation: { run: prepareDocuments } });

test("the documents, a page and its editor", async ({ page }) => {
  const layout = layoutOf(page);
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
  await openFolder(page, documents.specs);
  await expect(treeOf(page).getByRole("link", { name: documents.login })).toBeVisible();
  await inFourThemes(page, `documents-${layout}`, MILESTONE);
  await openDocument(page, "login");
  await expect(page.getByRole("heading", { name: "Known problems" })).toBeVisible();
  await inFourThemes(page, `documents-page-${layout}`, MILESTONE);
  await editButton(page).click();
  await expect(
    page.getByRole("textbox", { name: t("documents.page-text", { name: documents.login }) }),
  ).toBeVisible();
  await inFourThemes(page, `documents-editing-${layout}`, MILESTONE);
  await page.getByRole("button", { name: t("common.cancel"), exact: true }).click();
  await showInfo(page);
  await inFourThemesAsWindow(page, `documents-info-${layout}`, MILESTONE);
});

test("New page and Move to …", async ({ page }) => {
  const layout = layoutOf(page);
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
  await page
    .getByRole("button", { name: t("documents.more-of", { name: documents.specs }) })
    .click();
  await page.getByRole("button", { name: t("documents.new-page-here"), exact: true }).click();
  await expect(
    page.getByRole("dialog", { name: t("documents.new-page-in", { folder: documents.specs }) }),
  ).toBeVisible();
  await inFourThemesAsWindow(page, `documents-new-page-${layout}`, MILESTONE);
  await page.getByRole("button", { name: t("common.cancel"), exact: true }).click();
  await page
    .getByRole("button", { name: t("documents.more-of", { name: documents.checklist }) })
    .click();
  await page.getByRole("button", { name: t("documents.move-to"), exact: true }).click();
  await expect(
    page.getByRole("dialog", { name: t("documents.move-title", { name: documents.checklist }) }),
  ).toBeVisible();
  await inFourThemesAsWindow(page, `documents-move-to-${layout}`, MILESTONE);
});

test("the Documents of an issue and the ready-made pages", async ({ page }) => {
  const layout = layoutOf(page);
  await signIn(page, ada);
  await page.goto(issueAddress("WEB-1"));
  await expect(page.getByRole("region", { name: t("documents.of-issue") })).toBeVisible();
  await inFourThemes(page, `documents-of-issue-${layout}`, MILESTONE);
  await page.goto(paths.readyMadePages);
  await expect(page.getByText(readyMade.name, { exact: true })).toBeVisible();
  await inFourThemes(page, `ready-made-pages-${layout}`, MILESTONE);
  await page.goto(filled(paths.readyMadePage, routeParam.page, readyMade.id));
  await expect(page.getByRole("heading", { name: readyMade.name, level: 1 })).toBeVisible();
  await inFourThemes(page, `ready-made-page-${layout}`, MILESTONE);
});
