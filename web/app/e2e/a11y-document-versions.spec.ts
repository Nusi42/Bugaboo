import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { prepareVersions, versionedFile } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT, showInfo } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { expectStill, landmarkOf, movementWhile } from "./support/movement.ts";

// The accessibility suite for the versions panel and the compare window (TEST-A11Y, UX §4.8, DOC-02): reached with the
// keyboard only, in the four themes, on a computer and on a phone (the file is run for both), and the page keeps
// still while the versions are read.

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
  const window = page.getByRole("dialog");
  await expect(window).toBeVisible();
  await expectGoodInEveryLook(page);
  await page.keyboard.press("Escape");
  await expect(window).toBeHidden();
});

test("doc_02 the page keeps still while its versions are read", async ({ page }) => {
  await signIn(page, ada);
  const { promise: held, resolve: release } = Promise.withResolvers<void>();
  await page.route(/\/documents\/[^/]+\/versions/u, async (route) => {
    await held;
    await route.continue();
  });
  await page.goto(fileAddress());
  const heading = page.getByRole("heading", { name: versionedFile.name, level: 1 });
  await expect(heading).toBeVisible();
  const landmarks = [await landmarkOf(heading, "heading")];
  const movement = await movementWhile(page, landmarks, async () => {
    release();
    await expect(
      page.getByRole("list", { name: t("documents.versions.title") }).getByRole("listitem"),
    ).toHaveCount(3);
  });
  expectStill(movement);
});
