import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";

import { documentAddress } from "../src/shared/document-address.ts";
import { addressInProject, paths } from "../src/shared/paths.ts";
import { ada, signInThroughApi } from "./support/accounts.ts";
import {
  DOCUMENTS_PROJECT,
  createDocument,
  documentIds,
  documents,
  prepareDocuments,
} from "./support/documents.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";

// The address of a document (ADR-0051, decision 2, UX §2.1): only its ID counts. A stale name is put right without a
// new entry in the history, an old short name of the project keeps the document open, and an address with an ID the
// reader may not open is "Not found", whatever name follows it.

test.use({ preparation: { run: prepareDocuments } });
test.describe.configure({ mode: "serial" });

test("doc_01 a stale name in the address of a document is put right", async ({ page }) => {
  await signIn(page, ada);
  const top = addressInProject(paths.projectDocuments, DOCUMENTS_PROJECT);
  await page.goto(top);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, documentIds.login, "an old name"));
  await expect(page.getByRole("heading", { name: documents.login, level: 1 })).toBeVisible();
  await expect(page).toHaveURL(
    documentAddress(DOCUMENTS_PROJECT, documentIds.login, documents.login),
  );
  // The name was put right in place of the address: Back leads to the page before, not to the old name.
  await page.goBack();
  await expect(page).toHaveURL(new RegExp(`${top}$`, "u"));
});

test("doc_01 a page with a name in other scripts opens once and stays", async ({
  page,
  server,
}) => {
  const name = "Übersicht 東京";
  const admin = await signInThroughApi(server, ada);
  const id = await createDocument(admin, { kind: "page", name });
  await admin.dispose();
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, id, name));
  await expect(page.getByRole("heading", { name, level: 1 })).toBeVisible();
  await expect(page).toHaveURL(documentAddress(DOCUMENTS_PROJECT, id, name));
});

test("doc_01 an address that names no document the reader may open is not found", async ({
  page,
}) => {
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, "ZZZZZZZZ", documents.login));
  await expect(page.getByRole("heading", { name: t("page.not-found.title") })).toBeVisible();
});

test("doc_01 an old short name of the project keeps the document open", async ({
  page,
  server,
}) => {
  const admin = await signInThroughApi(server, ada);
  const project = dataOf(
    await admin.client.GET("/api/v1/projects/{project}", {
      params: { path: { project: DOCUMENTS_PROJECT } },
    }),
  ).project;
  await admin.client.PATCH("/api/v1/projects/{project}", {
    params: { path: { project: project.id } },
    body: { version: project.version, short_name: "SITE" },
  });
  await admin.dispose();
  await signIn(page, ada);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, documentIds.login, documents.login));
  await expect(page).toHaveURL(documentAddress("SITE", documentIds.login, documents.login));
  await expect(page.getByRole("heading", { name: documents.login, level: 1 })).toBeVisible();
});
