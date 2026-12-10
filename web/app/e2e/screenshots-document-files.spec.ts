import { t } from "@bugaboo/messages";

import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { lockedFileAddress, prepareLocks } from "./support/document-files-scene.ts";
import { chooseInRow, DOCUMENTS_PROJECT, documents } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes, inFourThemesAsWindow } from "./support/four-themes.ts";
import { layoutOf } from "./support/layout.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// Files, versions, locks, the trash and restrictions of the documents in the four themes on a computer and a phone
// (DOC-02, DOC-03, DOC-07, DOC-08, ATT-05, UX §4.8). Only taken when `BB_SCREENSHOT_DIR` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/document-files";

test.describe("a locked file", () => {
  test.use({ preparation: { run: prepareLocks } });

  test("the lock badge, Upload new version and Restricted", async ({ page }) => {
    const layout = layoutOf(page);
    await signIn(page, ada);
    await page.goto(lockedFileAddress());
    await expect(page.getByRole("region", { name: t("documents.lock.name") })).toBeVisible();
    await inFourThemes(page, `document-file-lock-${layout}`, MILESTONE);
    await page.getByRole("button", { name: t("documents.upload.open"), exact: true }).click();
    await expect(page.getByRole("dialog")).toBeVisible();
    await inFourThemesAsWindow(page, `document-upload-${layout}`, MILESTONE);
    await page.getByRole("button", { name: t("common.cancel"), exact: true }).click();
    await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
    await chooseInRow(page, documents.specs, t("documents.restricted.menu"));
    await expect(page.getByRole("dialog")).toBeVisible();
    await inFourThemesAsWindow(page, `document-restricted-${layout}`, MILESTONE);
  });
});
