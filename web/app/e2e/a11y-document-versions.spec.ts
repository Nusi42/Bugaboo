import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { prepareVersions, versionedFile } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT, showInfo } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { layoutOf } from "./support/layout.ts";
import { expectStill, landmarkOf, movementWhile } from "./support/movement.ts";

// The accessibility suite for the versions panel and the compare window (TEST-A11Y, UX §4.8, DOC-02): reached with the
// keyboard only, in the four themes, on a computer and on a phone (the file is run for both).

test.use({ preparation: { run: prepareVersions } });

/** How long the read of the versions takes in a test: slow, but under the time after which grey shapes show. */
const READ_DELAY_MS = 150;

/** The address of the file of the scene. */
function fileAddress(): string {
  return documentAddress(DOCUMENTS_PROJECT, versionedFile.id, versionedFile.name);
}

test("a11y compare by keys: the versions panel and the compare window", async ({ page }) => {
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
  // *Escape* gives the focus back to the button that opened the window.
  await page.keyboard.press("Escape");
  await expect(window).toBeHidden();
  await expect(compare).toBeFocused();
});

test("doc_02 the page keeps still while its versions are read the first time", async ({ page }) => {
  // The side of a tablet or a phone is read when *Info* opens it; on a computer it stands beside the page from the start.
  test.skip(layoutOf(page) === "computer", "The versions are read with the page on a computer.");
  await signIn(page, ada);
  // The read is slow, but not slower than the 0.3 s after which grey shapes show.
  await page.route(/\/documents\/[^/]+\/versions/u, async (route) => {
    await page.waitForTimeout(READ_DELAY_MS);
    await route.continue();
  });
  await page.goto(documentAddress(DOCUMENTS_PROJECT, versionedFile.id, versionedFile.name));
  const landmarks = [await landmarkOf(page.locator('[data-part="document-head.name"]'), "heading")];
  const movement = await movementWhile(page, landmarks, async () => {
    await showInfo(page);
    await expect(
      page.getByRole("list", { name: t("documents.versions.title") }).getByRole("listitem"),
    ).toHaveCount(3);
  });
  expectStill(movement);
});
