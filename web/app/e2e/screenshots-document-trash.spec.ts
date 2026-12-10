import { t } from "@bugaboo/messages";

import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { prepareTrash } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes } from "./support/four-themes.ts";
import { layoutOf } from "./support/layout.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// The trash of a project's documents in the four themes on a computer and a phone (DOC-08, UX §4.8). Only taken when
// `BB_SCREENSHOT_DIR` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/document-files";

test.describe("the trash", () => {
  test.use({ preparation: { run: prepareTrash } });

  test("the trash of a project's documents", async ({ page }) => {
    const layout = layoutOf(page);
    await signIn(page, ada);
    await page.goto(addressInProject(paths.projectDocumentsTrash, DOCUMENTS_PROJECT));
    await expect(page.getByRole("table", { name: t("documents.trash.list") })).toBeVisible();
    await inFourThemes(page, `document-trash-${layout}`, MILESTONE);
  });
});
