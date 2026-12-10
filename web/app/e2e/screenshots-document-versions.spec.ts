import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { ada } from "./support/accounts.ts";
import { prepareVersions, versionedFile } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT, documentIds, documents, showInfo } from "./support/documents.ts";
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

test.describe("a page", () => {
  test.use({ preparation: { run: prepareVersions } });

  test("the compare of a page and the question of Delete this version", async ({ page }) => {
    const layout = layoutOf(page);
    await signIn(page, ada);
    await page.goto(documentAddress(DOCUMENTS_PROJECT, documentIds.login, documents.login));
    await showInfo(page);
    const list = page.getByRole("list", { name: t("documents.versions.title") });
    await expect(list.getByRole("listitem")).toHaveCount(2);
    await list
      .getByRole("checkbox", { name: t("documents.versions.pick", { number: 1 }) })
      .locator("xpath=ancestor::label")
      .click();
    await list
      .getByRole("checkbox", { name: t("documents.versions.pick", { number: 2 }) })
      .locator("xpath=ancestor::label")
      .click();
    await page.getByRole("button", { name: t("documents.versions.compare"), exact: true }).click();
    const window = page.getByRole("dialog", {
      name: t("documents.compare.title", { older: 1, newer: 2 }),
    });
    await expect(window.locator("mark")).not.toHaveCount(0);
    await inFourThemesAsWindow(page, `document-compare-page-${layout}`, MILESTONE);
    // On a computer the window has a close control in its head too; the one of the footer comes last.
    await window
      .getByRole("button", { name: t("common.close"), exact: true })
      .last()
      .click();
    await list
      .getByRole("button", { name: t("documents.versions.delete-named", { number: 1 }) })
      .click();
    await expect(page.getByRole("alertdialog")).toBeVisible();
    await inFourThemesAsWindow(page, `document-delete-version-question-${layout}`, MILESTONE);
  });
});
