import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { ada } from "./support/accounts.ts";
import { longPage, createLongPage, prepareReach } from "./support/documents-reach-scene.ts";
import { DOCUMENTS_PROJECT } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemesAsWindow } from "./support/four-themes.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// The head of an open document in the four themes (UX §4.8): at the top and in the middle of a long page, as a person
// sees the screen, on a phone and on a computer. Only taken when \`BB_SCREENSHOT_DIR\` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/reach";

test.use({ preparation: { run: prepareReach } });

test("The head of a document at the top and scrolled", async ({ page, server }) => {
  const address = await createLongPage(server);
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, address, longPage.name));
  await expect(page.getByRole("button", { name: t("pins.pin"), exact: true })).toBeVisible();
  await inFourThemesAsWindow(page, "document-head-top", MILESTONE);
  await page.getByText("Paragraph 20 of").scrollIntoViewIfNeeded();
  await inFourThemesAsWindow(page, "document-head-scrolled", MILESTONE);
});
