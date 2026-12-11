import { t } from "@bugaboo/messages";

import { ada } from "./support/accounts.ts";
import { prepareTrash } from "./support/document-files-scene.ts";
import { documentIds, documents, openById, openDocumentsOfWeb } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes, inFourThemesAsWindow } from "./support/four-themes.ts";
import { layoutOf } from "./support/layout.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// A page that is in the trash when it is opened, and the window that uploads a first file, in the four themes on a
// computer and a phone (DOC-02, DOC-08, UX §4.8). Only taken when `BB_SCREENSHOT_DIR` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/document-files";

test.use({ preparation: { run: prepareTrash } });

test("an open page that is in the trash says so and offers Restore", async ({ page }) => {
  const layout = layoutOf(page);
  await signIn(page, ada);
  await openById(page, documentIds.checklist, documents.checklist);
  await expect(page.getByText(t("documents.trashed.notice"))).toBeVisible();
  await inFourThemes(page, `document-in-trash-${layout}`, MILESTONE);
});

test("Upload from New asks for a first file", async ({ page }) => {
  const layout = layoutOf(page);
  await signIn(page, ada);
  await openDocumentsOfWeb(page);
  await page.getByRole("button", { name: t("documents.new"), exact: true }).click();
  await page.getByRole("button", { name: t("documents.upload-new"), exact: true }).click();
  const window = page.getByRole("dialog", { name: t("documents.upload-new-title") });
  await window.getByRole("button", { name: t("documents.upload.submit"), exact: true }).click();
  await expect(window.getByText(t("documents.upload.choose-first"))).toBeVisible();
  await inFourThemesAsWindow(page, `document-upload-new-${layout}`, MILESTONE);
});
