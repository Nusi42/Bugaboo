import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { paths, projectAddress } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { addresses, handbook, prepareReach } from "./support/documents-reach-scene.ts";
import { DOCUMENTS_PROJECT, documentIds, documents } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes } from "./support/four-themes.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// Reaching documents in the four themes (CFG-05, CFG-03): Home with its two blocks, and the sidebar with a pinned page
// and the pages of the open project. Only taken when `BB_SCREENSHOT_DIR` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/reach";

test.use({ preparation: { run: prepareReach } });

test("Home with Mentions and Recently opened", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, documentIds.login, documents.login));
  await expect(
    page.getByRole("heading", { level: 1, name: documents.login }).first(),
  ).toBeVisible();
  await page.goto(paths.home);
  await expect(
    page
      .getByRole("region", { name: t("home.recent"), exact: true })
      .getByRole("link", { name: documents.login, exact: true }),
  ).toBeVisible();
  await inFourThemes(page, "home", MILESTONE);
});

test("A pinned page and the pages of the open project in the sidebar", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name === "phone", "a phone has the sheet More");
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, addresses.handbook, handbook.name));
  await page.getByRole("button", { name: t("pins.pin"), exact: true }).click();
  const pinned = page.getByRole("region", { name: t("pins.heading") });
  await expect(pinned.getByRole("link", { name: handbook.name, exact: true })).toBeVisible();
  await page.goto(projectAddress(DOCUMENTS_PROJECT));
  await expect(
    page
      .getByRole("navigation", { name: t("shell.menu") })
      .getByRole("link", { name: t("documents.nav"), exact: true }),
  ).toBeVisible();
  await inFourThemes(page, "sidebar-pages", MILESTONE);
});
