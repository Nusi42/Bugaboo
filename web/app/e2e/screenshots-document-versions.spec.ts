import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { ada } from "./support/accounts.ts";
import { prepareVersions, versionedFile } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT, showInfo } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes, inFourThemesAsWindow } from "./support/four-themes.ts";
import { layoutOf } from "./support/layout.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// The versions of a file and Compare in the four themes on a computer and a phone (DOC-02, UX §4.8). Only taken when
// `BB_SCREENSHOT_DIR` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/document-files";

test.describe("versions", () => {
  test.use({ preparation: { run: prepareVersions } });

  test("the versions of a file and Compare", async ({ page }) => {
    const layout = layoutOf(page);
    await signIn(page, ada);
    await page.goto(documentAddress(DOCUMENTS_PROJECT, versionedFile.id, versionedFile.name));
    await showInfo(page);
    const list = page.getByRole("list", { name: t("documents.versions.title") });
    await expect(list.getByRole("listitem")).toHaveCount(3);
    await inFourThemes(page, `document-versions-${layout}`, MILESTONE);
    await list
      .getByRole("checkbox", { name: t("documents.versions.pick", { number: 1 }) })
      .locator("xpath=ancestor::label")
      .click();
    await list
      .getByRole("checkbox", { name: t("documents.versions.pick", { number: 2 }) })
      .locator("xpath=ancestor::label")
      .click();
    await page.getByRole("button", { name: t("documents.versions.compare"), exact: true }).click();
    await expect(
      page.getByRole("dialog", { name: t("documents.compare.title", { older: 1, newer: 2 }) }),
    ).toBeVisible();
    await inFourThemesAsWindow(page, `document-compare-${layout}`, MILESTONE);
  });
});
