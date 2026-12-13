import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { prepareVersions } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { inFourThemes } from "./support/four-themes.ts";
import { layoutOf } from "./support/layout.ts";
import { restoreWhileEdited } from "./support/locked-files.ts";
import { screenshotFolder } from "./support/screenshots.ts";

// A trash that cannot be read and a page that is being edited when it is restored, in the four themes on a computer and a
// phone (DOC-02, DOC-08, UX §4.8). Only taken when `BB_SCREENSHOT_DIR` names the folder.
test.skip(screenshotFolder === undefined, "Set BB_SCREENSHOT_DIR to take the screenshots.");

/** Where the pictures go, below the folder the run was given. */
const MILESTONE = "M11/document-files";

test.use({ preparation: { run: prepareVersions } });

test("a trash that cannot be read says so", async ({ page }) => {
  const layout = layoutOf(page);
  await page.route("**/api/v1/projects/*/documents/trash*", (route) =>
    route.fulfill({ status: 403, json: { code: "access.forbidden", message: "no" } }),
  );
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocumentsTrash, DOCUMENTS_PROJECT));
  await expect(page.getByRole("alert")).toBeVisible();
  await inFourThemes(page, `document-trash-failed-${layout}`, MILESTONE);
});

test("Restore of a page that somebody is editing says who", async ({ page, server }) => {
  const layout = layoutOf(page);
  await signIn(page, ada);
  const letGo = await restoreWhileEdited(page, server, "Being edited right now");
  await inFourThemes(page, `document-restore-being-edited-${layout}`, MILESTONE);
  await letGo();
});
