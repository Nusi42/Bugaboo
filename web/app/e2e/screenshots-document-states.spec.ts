import { t } from "@bugaboo/messages";

import { ada } from "./support/accounts.ts";
import { chooseInOpened, chooseInRow, openById, openDocumentsOfWeb } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes, inFourThemesAsWindow } from "./support/four-themes.ts";
import { layoutOf } from "./support/layout.ts";
import {
  freshFolder,
  prepareStates,
  restrictBehindTheScreen,
  restrictWhileRefused,
} from "./support/restricted-scene.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// The states of the documents screens that only show once something is in the way, in the four themes on a computer and a
// phone (DOC-02, DOC-03, UX §4.8): New with Upload, Restricted inside a restricted folder, without a group for AI, and a
// Restricted window whose save failed. Only taken when `BB_SCREENSHOT_DIR` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/document-files";

test.use({ preparation: { run: prepareStates } });

test("New offers Upload for a first file", async ({ page }) => {
  const layout = layoutOf(page);
  await signIn(page, ada);
  await openDocumentsOfWeb(page);
  await page.getByRole("button", { name: t("documents.new"), exact: true }).click();
  await expect(
    page.getByRole("button", { name: t("documents.upload-new"), exact: true }),
  ).toBeVisible();
  await inFourThemes(page, `document-new-menu-${layout}`, MILESTONE);
});

test("Restricted inside a restricted folder lists only the groups of the folder above", async ({
  page,
  server,
}) => {
  const layout = layoutOf(page);
  const outer = await freshFolder(server, "Contracts");
  const inner = await freshFolder(server, "Drafts of contracts", outer);
  await restrictBehindTheScreen(server, outer);
  await signIn(page, ada);
  await openById(page, inner, "Drafts of contracts");
  await chooseInOpened(page, "Drafts of contracts", t("documents.restricted.menu"));
  await expect(page.getByRole("dialog")).toBeVisible();
  await inFourThemesAsWindow(page, `document-restricted-inside-${layout}`, MILESTONE);
});

test("Restricted waits for a group before a folder is kept from AI", async ({ page, server }) => {
  const layout = layoutOf(page);
  const name = "Plans for AI";
  await freshFolder(server, name);
  await signIn(page, ada);
  await openDocumentsOfWeb(page);
  await chooseInRow(page, name, t("documents.restricted.menu"));
  await expect(page.getByText(t("documents.restricted.kept-needs-group"))).toBeVisible();
  await inFourThemesAsWindow(page, `document-restricted-choose-group-${layout}`, MILESTONE);
});

test("a Restricted window whose save failed says so and stays open", async ({ page, server }) => {
  const layout = layoutOf(page);
  const name = "Refused save";
  await freshFolder(server, name);
  await signIn(page, ada);
  await openDocumentsOfWeb(page);
  await restrictWhileRefused(page, name);
  await inFourThemesAsWindow(page, `document-restricted-failed-${layout}`, MILESTONE);
});
