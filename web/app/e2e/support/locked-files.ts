import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { ada, bob, signInThroughApi, type Instance, type Person } from "./accounts.ts";
import {
  holdPageEditLock,
  lockFile,
  savePage,
  textFile,
  uploadFile,
} from "./document-files-scene.ts";
import { createDocument, DOCUMENTS_PROJECT, showInfo } from "./documents.ts";
import { documentAddress } from "../../src/shared/document-address.ts";

// Files that a test makes for itself in the scene of locks (the tests of a file share one server), and what the server says of them.

/**
 * Adds a file of two versions to WEB that `holder` has locked for editing, for a test that changes or only reads it
 * on its own; gives its address.
 */
export async function addLockedFile(
  server: Instance,
  name: string,
  holder: Person,
): Promise<string> {
  const admin = await signInThroughApi(server, ada);
  const id = await uploadFile(admin, textFile(name, "One."));
  await uploadFile(admin, textFile(name, "Two."), { document: id });
  const session = await signInThroughApi(server, holder);
  await lockFile(session, id);
  await session.dispose();
  await admin.dispose();
  return id;
}

/** Whether the lock of a file is the person's own, and how many versions it has, as the server says. */
export async function lockAndVersions(
  server: Instance,
  file: string,
): Promise<{ readonly mine: boolean | undefined; readonly versions: number }> {
  const check = await signInThroughApi(server, ada);
  const params = { path: { project: DOCUMENTS_PROJECT, document: file } };
  const read = dataOf(
    await check.client.GET("/api/v1/projects/{project}/documents/{document}", { params }),
  );
  const versions = dataOf(
    await check.client.GET("/api/v1/projects/{project}/documents/{document}/versions", { params }),
  );
  await check.dispose();
  return { mine: read.lock?.mine, versions: versions.items.length };
}

/**
 * Makes a page of two versions that Bob is editing, opens it as Ada and presses *Restore* of its first version: the page says
 * who is editing. Gives a function that lets the edit lock go.
 */
export async function restoreWhileEdited(
  page: Page,
  server: Instance,
  name: string,
): Promise<() => Promise<void>> {
  const admin = await signInThroughApi(server, ada);
  const id = await createDocument(admin, { kind: "page", name, text: "One.\n" });
  await savePage(admin, id, "Two.\n", "Second");
  await admin.dispose();
  const editor = await signInThroughApi(server, bob);
  await holdPageEditLock(editor, id);
  await page.goto(documentAddress(DOCUMENTS_PROJECT, id, name));
  await showInfo(page);
  await page
    .getByRole("button", { name: t("documents.versions.restore-named", { number: 1 }) })
    .click();
  await expect(
    page.getByText(new RegExp(`${bob.name}.*${t("editing.this-page")}`, "u")),
  ).toBeVisible();
  return () => editor.dispose();
}
