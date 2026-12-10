import { t } from "@bugaboo/messages";

import { ada } from "./support/accounts.ts";
import { lockedFile, lockedFileAddress, prepareLocks } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT } from "./support/documents.ts";
import { answerChecked, HELD_BACK, WAITING } from "./support/file-check-states.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes } from "./support/four-themes.ts";
import { layoutOf } from "./support/layout.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// A file that waits for its virus check and a file that was held back, in the four themes on a computer and a phone
// (ATT-05, ADR-0052, UX §4.8). Only taken when `BB_SCREENSHOT_DIR` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/document-files";

test.use({ preparation: { run: prepareLocks } });

for (const [name, state, words] of [
  ["waiting", WAITING, "files.waiting-for-check"],
  ["held-back", HELD_BACK, "files.held-back"],
] as const) {
  test(`a file that is ${name}`, async ({ page }) => {
    const layout = layoutOf(page);
    await signIn(page, ada);
    await page.route(
      `**/api/v1/projects/${DOCUMENTS_PROJECT}/documents/${lockedFile.id}`,
      (route) => answerChecked(route, () => state),
    );
    await page.goto(lockedFileAddress());
    await expect(page.getByText(t(words))).toBeVisible();
    await inFourThemes(page, `document-file-${name}-${layout}`, MILESTONE);
  });
}
