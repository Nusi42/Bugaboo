import { t } from "@bugaboo/messages";

import { addressInProject, paths } from "../src/shared/paths.ts";
import { projectPages } from "../src/shared/project-pages.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import { prepareTrash } from "./support/document-files-scene.ts";
import { DOCUMENTS_PROJECT, documents } from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { layoutOf } from "./support/layout.ts";

// The trash of a project's documents (DOC-08, ADR-0051, decision 11, UX §4.8): what was deleted on its own, newest first,
// with who and when, and *Restore*.

test.use({ preparation: { run: prepareTrash } });

test("doc_08 a deleted folder is restored from the trash", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocumentsTrash, DOCUMENTS_PROJECT));
  const list = page.getByRole("table", { name: t("documents.trash.list") });
  // The folder first (the newest), then the page; what is inside the folder came with it and is not listed on its own.
  const rows = list.getByRole("row").filter({ has: page.getByRole("rowheader") });
  await expect(rows).toHaveCount(2);
  await expect(rows.first()).toContainText(documents.specs);
  await expect(rows.first()).toContainText(ada.name);
  await expect(rows.nth(1)).toContainText(documents.checklist);
  // Both sat at the top of the project's documents.
  await expect(rows.first()).toContainText(t("documents.trash.from-top"));
  await expectGoodInEveryLook(page);
  await list
    .getByRole("button", { name: t("documents.trash.restore-named", { name: documents.specs }) })
    .click();
  await expect(rows).toHaveCount(1);
  await expect(rows.first()).toContainText(documents.checklist);
});

test("doc_08 the top bar of the trash names the trash", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocumentsTrash, DOCUMENTS_PROJECT));
  await expect(page.getByRole("table", { name: t("documents.trash.list") })).toBeVisible();
  await expect(page.getByRole("banner")).toContainText(t(projectPages.documentsTrash.name));
});

test("doc_08 the trail of the trash on a computer leads back to the documents", async ({
  page,
}) => {
  test.skip(layoutOf(page) === "phone", "A phone shows the title of the page only.");
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocumentsTrash, DOCUMENTS_PROJECT));
  const trail = page.getByRole("navigation", { name: t("shell.trail") });
  await expect(trail.getByRole("link", { name: t("documents.nav"), exact: true })).toBeVisible();
  await expect(trail.getByText(t(projectPages.documentsTrash.name), { exact: true })).toBeVisible();
});
