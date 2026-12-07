import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { prepareTrash } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// The accessibility suite for the screens of files, versions, locks, the trash and restrictions of a project's
// documents (TEST-A11Y, UX §4.8, DOC-02, DOC-03, DOC-07, DOC-08): in the four themes, also with more contrast, on a
// computer and on a phone (the file is run for both).

test.use({ preparation: { run: prepareTrash } });

test("a11y the trash of a project's documents", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocumentsTrash, DOCUMENTS_PROJECT));
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  await expectGoodInEveryLook(page);
});
