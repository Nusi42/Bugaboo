import { t } from "@bugaboo/messages";

import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import {
  DOCUMENTS_PROJECT,
  documents,
  openDocument,
  prepareDocuments,
  treeOf,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// The accessibility suite of the documents of a project (TEST-A11Y, UX §4.8): the tree, a page with its side, in the
// four themes, on a computer and on a phone (the file is run for both).

test.use({ preparation: { run: prepareDocuments } });

test("a11y the documents of a project and a page", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
  await expect(treeOf(page).getByRole("link", { name: documents.specs })).toBeVisible();
  await expectGoodInEveryLook(page);
  await openDocument(page, "login");
  await expect(page.getByRole("heading", { name: documents.login, level: 1 })).toBeVisible();
  await expect(
    page.getByText(t("documents.changed-line", { who: "", when: "" }).slice(0, 7)),
  ).toBeVisible();
  await expectGoodInEveryLook(page);
});
