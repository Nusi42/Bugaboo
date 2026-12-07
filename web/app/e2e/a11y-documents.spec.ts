import { t } from "@bugaboo/messages";

import { addressInProject, filled, paths, routeParam } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expectGoodInEveryLook } from "./support/checks.ts";
import {
  DOCUMENTS_PROJECT,
  documents,
  editButton,
  pageTextBox,
  showInfo,
  openDocument,
  prepareDocuments,
  readyMade,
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
  await expectGoodInEveryLook(page);
});

test("a11y the ready-made pages and the editor of one", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(paths.readyMadePages);
  await expect(page.getByText(readyMade.name, { exact: true })).toBeVisible();
  await expectGoodInEveryLook(page);
  await page.goto(filled(paths.readyMadePage, routeParam.page, readyMade.id));
  await expect(page.getByRole("heading", { name: readyMade.name, level: 1 })).toBeVisible();
  await expectGoodInEveryLook(page);
});

test("a11y the tree and the editor by keys alone", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
  // *Move to …*, the typed way of the drag, from the *More* of a row.
  const more = page.getByRole("button", {
    name: t("documents.more-of", { name: documents.checklist }),
    exact: true,
  });
  await more.focus();
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: t("documents.move-to"), exact: true }).focus();
  await page.keyboard.press("Enter");
  const window = page.getByRole("dialog", {
    name: t("documents.move-title", { name: documents.checklist }),
  });
  await expect(window).toBeVisible();
  await expectGoodInEveryLook(page);
  await page.keyboard.press("Escape");
  await expect(window).toBeHidden();
  // The editor with its toolbar, opened by *Edit*, and the side of the page.
  await openDocument(page, "login");
  await editButton(page).focus();
  await page.keyboard.press("Enter");
  await expect(pageTextBox(page, documents.login)).toBeVisible();
  await expect(page.getByRole("toolbar", { name: t("documents.toolbar") })).toBeVisible();
  await expectGoodInEveryLook(page);
  await showInfo(page);
  await expectGoodInEveryLook(page);
});
