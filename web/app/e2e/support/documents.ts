import { dataOf, type Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { documentAddress } from "../../src/shared/document-address.ts";
import { addressInProject, paths } from "../../src/shared/paths.ts";
import { ada, signInThroughApi, type ApiSession, type Instance } from "./accounts.ts";
import { prepareWeb } from "./issues.ts";
import { refusal } from "./answers.ts";
import { layoutOf } from "./layout.ts";

// The scene of the tests of the documents (DOC-01, UX §4.8): the project WEB of the tests of issues with the folders
// *Specs* (and *Drafts* inside it) and *How-tos*, the page *Login flow* in *Specs* that names WEB-1 and has two
// headings, and the page *Release checklist* at the top.

/** The project of the scene. */
export const DOCUMENTS_PROJECT = "WEB";

/** The names of the folders and pages of the scene, by what they are for. */
export const documents = {
  specs: "Specs",
  drafts: "Drafts",
  howTos: "How-tos",
  login: "Login flow",
  checklist: "Release checklist",
} as const;

/** The text of *Login flow*: two headings and a chip of WEB-1. */
export const loginText =
  "People sign in with a passkey first.\n\n## Known problems\n\nSee WEB-1.\n\n## Steps\n\nOpen the page.\n";

/** The addresses of the folders and pages of the scene, once it is made. */
export const documentIds: Record<keyof typeof documents, string> = {
  specs: "",
  drafts: "",
  howTos: "",
  login: "",
  checklist: "",
};

/** The ready-made page of the scene, once it is made. */
export const readyMade = {
  id: "",
  name: "Incident report",
  text: "## What happened\n\n## Next steps\n",
};

/** Makes a folder or a page of WEB through the API; its address. */
export async function createDocument(
  session: ApiSession,
  body: Schema<"NewDocumentBody">,
): Promise<string> {
  return dataOf(
    await session.client.POST("/api/v1/projects/{project}/documents", {
      params: { path: { project: DOCUMENTS_PROJECT } },
      body,
    }),
  ).id;
}

/** Gets a server ready for the tests of documents: WEB with the folders and pages of the scene. */
export async function prepareDocuments(server: Instance): Promise<void> {
  await prepareWeb(server);
  const admin = await signInThroughApi(server, ada);
  documentIds.specs = await createDocument(admin, { kind: "folder", name: documents.specs });
  documentIds.howTos = await createDocument(admin, { kind: "folder", name: documents.howTos });
  documentIds.drafts = await createDocument(admin, {
    kind: "folder",
    name: documents.drafts,
    folder: documentIds.specs,
  });
  documentIds.login = await createDocument(admin, {
    kind: "page",
    name: documents.login,
    folder: documentIds.specs,
    text: loginText,
  });
  documentIds.checklist = await createDocument(admin, {
    kind: "page",
    name: documents.checklist,
  });
  readyMade.id = dataOf(
    await admin.client.POST("/api/v1/ready-made-pages", {
      body: { name: readyMade.name, text: readyMade.text },
    }),
  ).id;
  await admin.dispose();
}

/** Opens a folder or page of the scene by its address. */
export async function openDocument(page: Page, which: keyof typeof documents): Promise<void> {
  await page.goto(documentAddress(DOCUMENTS_PROJECT, documentIds[which], documents[which]));
}

/** The tree of the documents. */
export function treeOf(page: Page): Locator {
  return page.getByRole("navigation", { name: t("documents.tree-label") });
}

/** The link of a folder, page or file in the tree. */
export function rowLink(page: Page, name: string): Locator {
  return treeOf(page).getByRole("link", { name, exact: true });
}

/**
 * Expects the tree to list the entry `name` or not, on the layouts that have a tree beside the open document (a phone shows
 * one or the other, so there is nothing to look at).
 */
export async function expectInTree(page: Page, name: string, listed: boolean): Promise<void> {
  if (layoutOf(page) !== "phone") {
    await expect(rowLink(page, name)).toHaveCount(listed ? 1 : 0);
  }
}

/** Makes the trash of the project fail with a refusal, as the server words it, as when the person has lost the right. */
export async function failTrashRead(page: Page): Promise<void> {
  await page.route("**/api/v1/projects/*/documents/trash*", (route) =>
    route.fulfill(refusal(403, "access.forbidden")),
  );
}

/** The line of a row of the tree: what a pointer drags. */
export function rowLine(page: Page, name: string): Locator {
  return treeOf(page)
    .locator('[data-part="document-tree.line"]')
    .filter({ has: page.getByRole("link", { name, exact: true }) });
}

/** The row of the tree with its line: where a drag is dropped and the reason of a refusal stands. */
export function rowOf(page: Page, name: string): Locator {
  return treeOf(page)
    .locator('[data-part="document-tree.row"]')
    .filter({ has: page.getByRole("link", { name, exact: true }) })
    .first();
}

/** Opens the *More* of a row and chooses one of its entries. */
export async function chooseInRow(page: Page, name: string, entry: string): Promise<void> {
  await page.getByRole("button", { name: t("documents.more-of", { name }), exact: true }).click();
  await page.getByRole("button", { name: entry, exact: true }).click();
}

/**
 * Chooses an entry of the menu of the open folder, page or file: the *More* of its row beside the tree on a computer, the
 * *More* of the bar of a phone, which is the same menu (UX §3.3, §4.8).
 */
export async function chooseInOpened(page: Page, name: string, entry: string): Promise<void> {
  const more =
    layoutOf(page) === "phone"
      ? page.getByRole("button", { name: t("documents.more"), exact: true })
      : page.getByRole("button", { name: t("documents.more-of", { name }), exact: true });
  await more.click();
  await page.getByRole("button", { name: entry, exact: true }).click();
}

/** *Move to …* of a row, reached with the keys alone from its *More*: the window that opens. */
export async function openMoveTo(page: Page, name: string): Promise<Locator> {
  await page.getByRole("button", { name: t("documents.more-of", { name }), exact: true }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: t("documents.move-to"), exact: true }).focus();
  await page.keyboard.press("Enter");
  const window = page.getByRole("dialog", { name: t("documents.move-title", { name }) });
  await expect(window).toBeVisible();
  return window;
}

/** The toggle of a folder of the tree. */
function toggleOf(page: Page, name: string): Locator {
  return treeOf(page).getByRole("button", { name: t("documents.inside", { name }), exact: true });
}

/** Opens a folder of the tree, so what it holds shows. */
export async function openFolder(page: Page, name: string): Promise<void> {
  const toggle = toggleOf(page, name);
  if ((await toggle.getAttribute("aria-expanded")) !== "true") {
    await toggle.click();
  }
}

/** Closes a folder of the tree, so what it holds is hidden. */
export async function closeFolder(page: Page, name: string): Promise<void> {
  const toggle = toggleOf(page, name);
  if ((await toggle.getAttribute("aria-expanded")) === "true") {
    await toggle.click();
  }
}

/** The text box of the page editor of a page. */
export function pageTextBox(page: Page, name: string): Locator {
  return page.getByRole("textbox", { name: t("documents.page-text", { name }), exact: true });
}

/** The folder a document of WEB is in now, as the API says; `undefined` at the top. */
export async function folderOf(session: ApiSession, id: string): Promise<string | undefined> {
  const found = dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project: DOCUMENTS_PROJECT, document: id } },
    }),
  );
  return found.folder ?? undefined;
}

/** The newest version of the document named so in a folder of WEB, as the API gives it. */
export async function newestVersionOf(
  session: ApiSession,
  folder: string,
  name: string,
): Promise<Schema<"DocumentVersionItem"> | undefined> {
  const entries = dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents", {
      params: { path: { project: DOCUMENTS_PROJECT }, query: { folder } },
    }),
  ).items;
  const id = entries.find((entry) => entry.name === name)?.id;
  if (id === undefined || id === null) {
    return undefined;
  }
  const versions = dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents/{document}/versions", {
      params: { path: { project: DOCUMENTS_PROJECT, document: id } },
    }),
  );
  return versions.items[0];
}

/** Opens *Info* where the side of a page stands behind it (a tablet, a phone); on a computer the side is there. */
export async function showInfo(page: Page): Promise<void> {
  await expect(page.locator('[data-part="document-head.name"]')).toBeVisible();
  const info = page.getByRole("button", { name: t("documents.info"), exact: true });
  if (await info.isVisible()) {
    await info.click();
  }
}

/** *Edit* of the open page: beside its name, or in the bar of a phone. */
export function editButton(page: Page): Locator {
  return page.getByRole("button", { name: t("documents.edit"), exact: true });
}

/** The pattern a message matches, with what the app writes into `placeholder` (a moment) left open. */
export function messageLike(text: string, placeholder: string): RegExp {
  const escaped = text.replaceAll(/[$()*+.?[\\\]^{|}]/gu, String.raw`\$&`);
  return new RegExp(escaped.replace(placeholder, ".+"), "u");
}

/** Opens the documents of WEB. */
export async function openDocumentsOfWeb(page: Page): Promise<void> {
  await page.goto(addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT));
}

/** Opens a folder, page or file of WEB that the test made, by its address and name. */
export async function openById(page: Page, id: string, name: string): Promise<void> {
  await page.goto(documentAddress(DOCUMENTS_PROJECT, id, name));
}
