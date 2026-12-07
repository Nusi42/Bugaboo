import { dataOf } from "@bugaboo/api-client";

import { ada, idOf, signInThroughApi, type Instance } from "./accounts.ts";
import { addToGroup, createGroup } from "./access.ts";
import { createDocument, DOCUMENTS_PROJECT, prepareDocuments } from "./documents.ts";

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
