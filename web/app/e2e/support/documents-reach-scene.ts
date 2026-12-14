import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { type Page } from "@playwright/test";

import { ada, idOf, signInThroughApi, type Instance } from "./accounts.ts";
import { addToGroup, createGroup } from "./access.ts";
import { createDocument, DOCUMENTS_PROJECT, prepareDocuments } from "./documents.ts";
import { textPdf, uploadDocumentFile } from "./documents-pdf.ts";

// The wait for the text of a file, defined once beside the other waits in `files.ts`.
export { TEXT_READ_WAIT_MS } from "./files.ts";

// The scene of finding and reaching documents: the documents of the tests with a page of words and a restricted folder
// with a page that a person outside its group is not to find.

/** The words that only the page *Handbook* holds. */
export const handbookWord = "quokka";

/** The words that only a page in a restricted folder holds. */
export const payrollWord = "zebra";

export const handbook = {
  name: "Handbook",
  text: `Welcome aboard. The ${handbookWord} rules.\n`,
} as const;
export const payroll = {
  name: "Payroll rules",
  text: `Pay day is ruled by the ${payrollWord}.\n`,
} as const;
export const restrictedFolder = "Finance";

/** The file with the words inside its pages, and a word that only it holds. */
export const pdf = { name: "wireframes.pdf", word: "zephyrus" } as const;

export const addresses = { handbook: "", payroll: "" };

/** The scene of the documents, with a page of words and a restricted folder with a page that Bob is not to find. */
export async function prepareReach(server: Instance): Promise<void> {
  await prepareDocuments(server);
  const admin = await signInThroughApi(server, ada);
  addresses.handbook = await createDocument(admin, {
    kind: "page",
    name: handbook.name,
    text: handbook.text,
  });
  const folder = await createDocument(admin, { kind: "folder", name: restrictedFolder });
  addresses.payroll = await createDocument(admin, {
    kind: "page",
    name: payroll.name,
    folder,
    text: payroll.text,
  });
  await uploadDocumentFile(
    admin,
    pdf.name,
    textPdf(["Wireframes of the login", "Zephyrus colours"]),
  );
  const finance = await createGroup(admin, "Finance team");
  await addToGroup(admin, finance, await idOf(server, ada));
  const read = dataOf(
    await admin.client.GET("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project: DOCUMENTS_PROJECT, document: folder } },
    }),
  );
  await admin.client.PUT("/api/v1/projects/{project}/documents/{document}/restriction", {
    params: { path: { project: DOCUMENTS_PROJECT, document: folder } },
    body: { version: read.version, groups: [finance], kept_from_ai: false },
  });
  await admin.dispose();
}

/** The box of *Search documents*. */
export function searchBox(page: Page) {
  return page.getByRole("searchbox", { name: t("documents.search-label"), exact: true });
}

/** The word that many pages hold, so a search has more hits than one page of them. */
export const manyWord = "agenda";

/** How many pages hold [`manyWord`]: more than one page of hits (50) holds. */
const MANY = 55;

/** The scene of the pictures of search: [`prepareReach`] and many pages with a word, one of them in nested folders. */
export async function prepareHits(server: Instance): Promise<void> {
  await prepareReach(server);
  const admin = await signInThroughApi(server, ada);
  const outer = await createDocument(admin, { kind: "folder", name: "Meetings" });
  const inner = await createDocument(admin, { kind: "folder", name: "2026", folder: outer });
  await createDocument(admin, {
    kind: "page",
    name: "Kick-off",
    folder: inner,
    text: `The ${manyWord} of the kick-off.\n`,
  });
  const names = Array.from({ length: MANY }, (_, number) => `Meeting ${String(number + 1)}`);
  await Promise.all(
    names.map((name) =>
      createDocument(admin, { kind: "page", name, text: `The ${manyWord} of ${name}.\n` }),
    ),
  );
  await admin.dispose();
}

/** A long page, to look at its head while it is scrolled. */
export const longPage = { name: "Long page", paragraphs: 40 } as const;

/** Creates the long page of [`longPage`] at the top of WEB; its address. */
export async function createLongPage(server: Instance): Promise<string> {
  const admin = await signInThroughApi(server, ada);
  const text = Array.from(
    { length: longPage.paragraphs },
    (_, number) => `Paragraph ${String(number + 1)} of a page that is long enough to scroll.\n`,
  ).join("\n");
  const address = await createDocument(admin, { kind: "page", name: longPage.name, text });
  await admin.dispose();
  return address;
}
