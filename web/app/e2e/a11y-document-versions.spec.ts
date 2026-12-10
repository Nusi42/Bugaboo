import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { prepareVersions, versionedFile } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT, showInfo } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// The accessibility suite for the versions panel and the compare window (TEST-A11Y, UX §4.8, DOC-02): reached with the
// keyboard only, in the four themes, on a computer and on a phone (the file is run for both).

test.use({ preparation: { run: prepareVersions } });

/** The address of the file of the scene. */
function fileAddress(): string {
  return documentAddress(DOCUMENTS_PROJECT, versionedFile.id, versionedFile.name);
}

test("a11y the versions panel and the compare window, with the keyboard only", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(fileAddress());
  await showInfo(page);
  const list = page.getByRole("list", { name: t("documents.versions.title") });
  await expect(list.getByRole("listitem")).toHaveCount(3);
  await expectGoodInEveryLook(page);
  await list.getByRole("checkbox", { name: t("documents.versions.pick", { number: 1 }) }).focus();
  await page.keyboard.press("Space");
  await list.getByRole("checkbox", { name: t("documents.versions.pick", { number: 2 }) }).focus();
  await page.keyboard.press("Space");
  const compare = page.getByRole("button", { name: t("documents.versions.compare"), exact: true });
  await compare.focus();
  await page.keyboard.press("Enter");
  const window = page.getByRole("dialog", {
    name: t("documents.compare.title", { older: 1, newer: 2 }),
  });
  await expect(window).toBeVisible();
  await expectGoodInEveryLook(page);
  await page.keyboard.press("Escape");
  await expect(window).toBeHidden();
});
