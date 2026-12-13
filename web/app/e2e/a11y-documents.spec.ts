import { t } from "@bugaboo/messages";
import { type Locator } from "@playwright/test";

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
  closeFolder,
  openFolder,
  openMoveTo,
  prepareDocuments,
  readyMade,
  rowLink,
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
  const window = await openMoveTo(page, documents.checklist);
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

test("a11y the tree moves a document by keys", async ({ page }) => {
  await signIn(page, ada);
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
  const openMove = (): Promise<Locator> => openMoveTo(page, documents.checklist);
  const moveHere = async (window: Locator): Promise<void> => {
    await window.getByRole("button", { name: t("documents.move-here"), exact: true }).focus();
    await page.keyboard.press("Enter");
    await expect(window).toBeHidden();
  };
  const into = await openMove();
  await into
    .getByRole("button", {
      name: t("documents.open-folder", { name: documents.howTos }),
      exact: true,
    })
    .focus();
  await page.keyboard.press("Enter");
  await expectGoodInEveryLook(page);
  await moveHere(into);
  // The folder is closed: the page is no longer in the rows at the top, and it shows again only once the folder is open.
  await closeFolder(page, documents.howTos);
  await expect(rowLink(page, documents.checklist)).toHaveCount(0);
  await openFolder(page, documents.howTos);
  await expect(rowLink(page, documents.checklist)).toBeVisible();
  await expectGoodInEveryLook(page);
  // Moved back to the top, it shows with the folder closed again.
  await moveHere(await openMove());
  await closeFolder(page, documents.howTos);
  await expect(rowLink(page, documents.checklist)).toBeVisible();
});

test("a11y the editor's toolbar by keys", async ({ page }) => {
  await signIn(page, ada);
  await openDocument(page, "login");
  await editButton(page).focus();
  await page.keyboard.press("Enter");
  const toolbar = page.getByRole("toolbar", { name: t("documents.toolbar") });
  await expect(toolbar).toBeVisible();
  const heading = toolbar.getByRole("button", { name: t("documents.heading-tool"), exact: true });
  const bold = toolbar.getByRole("button", { name: t("documents.bold-tool"), exact: true });
  // The arrow keys walk the toolbar from its first tool; every tool names its key to a screen reader.
  await heading.focus();
  await page.keyboard.press("ArrowRight");
  await expect(heading).not.toBeFocused();
  await expect(bold).toBeFocused();
  await expect(bold).toHaveAttribute("aria-keyshortcuts", /Control\+B/u);
  await expectGoodInEveryLook(page);
  // A tool is pressed with the keyboard, and the text box takes the keys back.
  await page.keyboard.press("Space");
  await expect(bold).toHaveAttribute("aria-pressed", "true");
  await pageTextBox(page, documents.login).focus();
  await expect(pageTextBox(page, documents.login)).toBeFocused();
});

test("a11y a chip says the issue's ID, status and title", async ({ page }) => {
  await signIn(page, ada);
  await openDocument(page, "login");
  // A chip is read in its place in the text, as the accessibility tree gives it: the ID, the status, then the title (a word
  // joiner after the ID, which a screen reader does not say, keeps the status on the line of the ID).
  await expect(
    page.locator('[data-part="document-page.text"] p').filter({ hasText: "See WEB-1" }),
  ).toMatchAriaSnapshot(
    "- paragraph: /See WEB-1\\u2060? Open Login fails after password reset\\./",
  );
});
