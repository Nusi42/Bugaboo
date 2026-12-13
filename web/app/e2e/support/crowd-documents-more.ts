import { t } from "@bugaboo/messages";
import { type Browser, expect } from "@playwright/test";

import { ada, signInThroughApi, type ApiSession, type Instance } from "./accounts.ts";
import { crowd } from "./crowd.ts";
import {
  crowdDocumentIds,
  crowdDocuments,
  draftOf,
  pressSave,
  readDocument,
} from "./crowd-documents.ts";
import { signedInPage, type ScreenLook } from "./crowd-pages.ts";
import { answerOf, signedIn } from "./crowd-plan.ts";
import { answerTo } from "./sequence.ts";
import { deleteDocument, restrictFolder, textFile, uploadFile } from "./document-files-scene.ts";
import {
  DOCUMENTS_PROJECT,
  editButton,
  messageLike,
  openById,
  openDocumentsOfWeb,
  pageTextBox,
  rowLink,
} from "./documents.ts";

// Ten people on files and folders at the same time (architecture §11, DOC-03, DOC-07, DOC-08):
// two people lock one file at the same moment while new versions are uploaded, a folder is deleted
// while a page in it is edited, and a folder is restricted while people read it. The rules are
// judged by `bb-load-check` (crates/bb-load-check/src/documents.rs) and the tests of the server of
// the same names.

/** Ben and Cleo of the crowd: Ben is in the group *Design*, Cleo is not. */
const [, ben = ada, cleo = ada] = crowd;

/** What stands for a moment in a message the test looks for. */
const SINCE = "SINCE";

/** Locks the file of the crowd on its version now; whether the lock was given. */
async function lockThePlan(session: ApiSession): Promise<boolean> {
  const params = { path: { project: DOCUMENTS_PROJECT, document: crowdDocumentIds.plan } };
  const { version } = await readDocument(session, crowdDocumentIds.plan);
  const answer = await answerOf(
    session.client.POST("/api/v1/projects/{project}/documents/{document}/lock", {
      params,
      body: { version },
    }),
  );
  return answer === "kept";
}

/** Uploads a new version of the file of the crowd; `kept`, or the code of its refusal. */
function uploadThePlan(session: ApiSession, text: string): Promise<string> {
  return answerOf(
    uploadFile(session, textFile(crowdDocuments.plan, text), { document: crowdDocumentIds.plan }),
  );
}

/**
 * Ben and Cleo lock the file at the same moment: one gets the lock, and Ada's page says who holds it. The other's upload
 * is refused while it is locked; the holder's new version ends the lock, and then the other's goes in.
 */
export async function twoPeopleLockOneFile(
  browser: Browser,
  server: Instance,
  look: ScreenLook,
): Promise<void> {
  const [benSession, cleoSession] = await signedIn(server, [ben, cleo]);
  if (benSession === undefined || cleoSession === undefined) {
    throw new Error("Ben and Cleo are signed in");
  }
  const locked = await Promise.all([lockThePlan(benSession), lockThePlan(cleoSession)]);
  expect(locked.filter(Boolean)).toHaveLength(1);
  const [holder, other] = locked[0] ? [ben, cleo] : [cleo, ben];
  const [holderSession, otherSession] = locked[0]
    ? [benSession, cleoSession]
    : [cleoSession, benSession];
  const page = await signedInPage(browser, server, ada, look);
  await openById(page, crowdDocumentIds.plan, crowdDocuments.plan);
  const badge = t("documents.lock.badge", { name: holder.name, since: SINCE });
  await expect(page.getByText(messageLike(badge, SINCE)).first()).toBeVisible();
  expect(await uploadThePlan(otherSession, `Not while ${holder.name} holds it.`)).toBe(
    "document.file-locked",
  );
  expect(await uploadThePlan(holderSession, `The plan of ${holder.name}.`)).toBe("kept");
  expect(await uploadThePlan(otherSession, `The plan of ${other.name}.`)).toBe("kept");
  const versions = await holderSession.client.GET(
    "/api/v1/projects/{project}/documents/{document}/versions",
    { params: { path: { project: DOCUMENTS_PROJECT, document: crowdDocumentIds.plan } } },
  );
  expect(versions.data?.items).toHaveLength(3);
  await Promise.all([benSession.dispose(), cleoSession.dispose(), page.context().close()]);
}

/**
 * Ben edits *Notes of Monday* and his tab keeps his text as a draft; Ada deletes *Meeting notes* meanwhile. His save
 * is refused, and when Ada brings the folder back the page offers him his draft.
 */
export async function aFolderDeletedWhileAPageInItIsEdited(
  browser: Browser,
  server: Instance,
  look: ScreenLook,
): Promise<void> {
  const ids = crowdDocumentIds;
  const names = crowdDocuments;
  const text = "Ben's notes of the meeting.";
  const page = await signedInPage(browser, server, ben, look);
  await openById(page, ids.monday, names.monday);
  await editButton(page).click();
  const box = pageTextBox(page, names.monday);
  await box.click();
  await page.keyboard.type(text);
  const beat = answerTo(page, "POST", "/api/v1/edit-locks/renew");
  const benSession = await signInThroughApi(server, ben);
  const { target } = await readDocument(benSession, ids.monday);
  // The next heartbeat of the lock keeps the text as his draft on the server.
  await beat;
  expect(await draftOf(benSession, target)).toBe(text);
  const admin = await signInThroughApi(server, ada);
  await deleteDocument(admin, ids.notes);
  // His save is refused: the page is in the trash; the text stays where he typed it.
  await pressSave(page, names.monday, "Notes");
  await expect(box).toContainText(text);
  const restored = await admin.client.POST(
    "/api/v1/projects/{project}/documents/{document}/restore",
    { params: { path: { project: DOCUMENTS_PROJECT, document: ids.notes } } },
  );
  expect(restored.response.ok).toBe(true);
  expect(await draftOf(benSession, target)).toBe(text);
  await page.reload();
  await editButton(page).click();
  const found = t("editing.draft-found", { thing: t("editing.this-page"), when: SINCE });
  await expect(page.getByText(messageLike(found, SINCE)).first()).toBeVisible();
  await Promise.all([benSession.dispose(), admin.dispose(), page.context().close()]);
}

/** The addresses a person's reads of the documents of WEB name: the top and the folder *Design*. */
async function readWeb(session: ApiSession): Promise<readonly string[]> {
  const path = { project: DOCUMENTS_PROJECT };
  const top = session.client.GET("/api/v1/projects/{project}/documents", { params: { path } });
  const inside = session.client.GET("/api/v1/projects/{project}/documents", {
    params: { path, query: { folder: crowdDocumentIds.design } },
  });
  // A folder the person may not see answers as one that does not exist: it names nothing.
  const [topRead, insideRead] = await Promise.all([answerOf(top), answerOf(inside)]);
  const items = [
    ...(topRead === "kept" ? ((await top).data?.items ?? []) : []),
    ...(insideRead === "kept" ? ((await inside).data?.items ?? []) : []),
  ];
  return items.flatMap((item) => (typeof item.id === "string" ? [item.id] : []));
}

/**
 * The ten read the documents of WEB while Ada restricts *Design* to its group: no read sent after the restriction gives
 * a person outside the group anything inside it, and Cleo's tree no longer shows it.
 */
export async function aRestrictionUnderLoadLeaksNothing(
  browser: Browser,
  server: Instance,
  look: ScreenLook,
): Promise<void> {
  const ids = crowdDocumentIds;
  const page = await signedInPage(browser, server, cleo, look);
  await openDocumentsOfWeb(page);
  await expect(rowLink(page, crowdDocuments.design)).toBeVisible();
  const sessions = await signedIn(server, crowd);
  const admin = sessions[0];
  if (admin === undefined) {
    throw new Error("Ada is signed in");
  }
  const before = Promise.all(sessions.map((session) => readWeb(session)));
  await restrictFolder(admin, ids.design, [ids.group]);
  await before;
  const after = await Promise.all(sessions.map((session) => readWeb(session)));
  const inside = new Set([ids.design, ids.colors]);
  const leaked = after
    .slice(2)
    .flat()
    .filter((id) => inside.has(id));
  expect(leaked).toEqual([]);
  expect(after[1]).toContain(ids.colors);
  await page.reload();
  await expect(rowLink(page, crowdDocuments.design)).toHaveCount(0);
  await Promise.all([...sessions.map((session) => session.dispose()), page.context().close()]);
}
