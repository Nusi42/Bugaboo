import { dataOf, type Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { type Locator, type Page } from "@playwright/test";

import { documentAddress } from "../../src/shared/document-address.ts";
import { ada, signInThroughApi, type ApiSession, type Instance } from "./accounts.ts";
import { prepareWeb } from "./issues.ts";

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
  "# Login flow\n\nPeople sign in with a passkey first.\n\n## Known problems\n\nSee WEB-1.\n";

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
  return page.getByRole("navigation", { name: t("documents.tree") });
}
