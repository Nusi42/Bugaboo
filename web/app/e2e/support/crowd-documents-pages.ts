import { t } from "@bugaboo/messages";
import { type Browser, expect, type Page } from "@playwright/test";

import { documentAddress } from "../../src/shared/document-address.ts";
import { ada, signInThroughApi, type ApiSession, type Instance } from "./accounts.ts";
import { crowd } from "./crowd.ts";
import {
  checklistTexts,
  crowdDocumentIds,
  crowdDocuments,
  draftOf,
  pressSave,
  readDocument,
  saveUnder,
  saveUntilKept,
  takeLock,
  letGo,
  versionsOf,
} from "./crowd-documents.ts";
import { signedInPage, type ScreenLook } from "./crowd-pages.ts";
import { answerOf, signedIn, STALE } from "./crowd-plan.ts";
import { DOCUMENTS_PROJECT, editButton, pageTextBox } from "./documents.ts";
import { answerTo, inOrder } from "./sequence.ts";

// Ten people write pages at the same time (architecture §11, DOC-02, DOC-07): two people on one
// page (*Ask … to finish*, *Edit anyway*), the ten on one page while it is moved, and a restore
// while somebody edits (*Compare and save*). No text is lost. The rules are judged by
// `bb-load-check` (crates/bb-load-check/src/documents.rs) and the tests of the server of the same
// names.

/** Ben of the crowd, a Team member who may not take a page over. */
const ben = crowd[1] ?? ada;

/** Opens a page of the crowd by its address and name. */
async function openPage(page: Page, id: string, name: string): Promise<void> {
  await page.goto(documentAddress(DOCUMENTS_PROJECT, id, name));
  await expect(editButton(page)).toBeVisible();
}

/** Types at the end of the text of the open page. */
async function typeAtTheEnd(page: Page, name: string, text: string): Promise<void> {
  await pageTextBox(page, name).click();
  await page.keyboard.press("Control+End");
  await page.keyboard.type(text);
}

/** Saves the open page with a change note; the editor closes. */
async function saveWithNote(page: Page, name: string, note: string): Promise<void> {
  await pressSave(page, name, note);
  await expect(pageTextBox(page, name)).toBeHidden();
}

/** The text of a page, as Ada reads it. */
async function textOf(server: Instance, document: string): Promise<string | undefined> {
  const admin = await signInThroughApi(server, ada);
  const { text } = await readDocument(admin, document);
  await admin.dispose();
  return text;
}

/** Moves a document of WEB into a folder, again on the newer version while saves come first. */
async function moveUntilKept(session: ApiSession, document: string, folder: string): Promise<void> {
  const { version } = await readDocument(session, document);
  const answer = await answerOf(
    session.client.PATCH("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project: DOCUMENTS_PROJECT, document } },
      body: { version, folder },
    }),
  );
  if (answer === STALE) {
    await moveUntilKept(session, document, folder);
  } else {
    expect(answer).toBe("kept");
  }
}

/**
 * Ben edits *Login flow*; Ada asks him to finish and takes it over; his late save is refused and his text is his draft.
 * Then the ten save into *Search language* at the same moments while Ada moves it between two folders: every text is a
 * version, and the page shows the last one.
 */
export async function tenPeopleOnPages(
  browser: Browser,
  server: Instance,
  look: ScreenLook,
): Promise<void> {
  const ids = crowdDocumentIds;
  const names = crowdDocuments;
  const benSession = await signInThroughApi(server, ben);
  const { version, target } = await readDocument(benSession, ids.login);
  const token = (await takeLock(benSession, target)) ?? "";
  const page = await signedInPage(browser, server, ada, look);
  await openPage(page, ids.login, names.login);
  await editButton(page).click();
  await page
    .getByRole("button", { name: t("editing.ask-to-finish", { name: ben.name }), exact: true })
    .click();
  const takenOver = answerTo(page, "POST", "/api/v1/edit-locks/edit-anyway");
  await page.getByRole("button", { name: t("editing.edit-anyway"), exact: true }).click();
  expect((await takenOver).ok()).toBe(true);
  await typeAtTheEnd(page, names.login, "Ada took the page over.");
  await saveWithNote(page, names.login, "Taken over");
  await expect(page.getByText("Ada took the page over.").first()).toBeVisible();
  const late = await saveUnder(benSession, ids.login, { version, token }, "Ben's text.");
  // Ada saved and let go: Ben's lock is gone, whichever way the server words it.
  expect(["edit.taken-over", "edit.lock-lost"]).toContain("refused" in late ? late.refused : "");
  expect(await draftOf(benSession, target)).toBe("Ben's text.");
  // The ten write into one page while it moves between two folders.
  const sessions = await signedIn(server, crowd);
  const texts = crowd.map((person) => `A line of ${person.name}.`);
  const mover = sessions[0] ?? benSession;
  const moves = [ids.oldSpecs, ids.specs].map(
    (folder) => () => moveUntilKept(mover, ids.search, folder),
  );
  const [kept] = await Promise.all([
    Promise.all(sessions.map((session, at) => saveUntilKept(session, ids.search, texts[at] ?? ""))),
    inOrder(moves),
  ]);
  const versions = await versionsOf(mover, ids.search);
  expect(versions.length).toBe(crowd.length + 1);
  const last = texts[kept.indexOf(Math.max(...kept))] ?? "";
  await openPage(page, ids.search, names.search);
  await expect(page.getByText(last).first()).toBeVisible();
  await Promise.all([
    ...sessions.map((session) => session.dispose()),
    benSession.dispose(),
    page.context().close(),
  ]);
}

/**
 * Ben edits *Release checklist*; Ada takes it over and restores its first version. Ben's save is refused, *Compare and
 * save* shows the restored text next to his, and he keeps his own: it is the newest version.
 */
export async function aRestoreWhileSomebodyEdits(
  browser: Browser,
  server: Instance,
  look: ScreenLook,
): Promise<void> {
  const ids = crowdDocumentIds;
  const names = crowdDocuments;
  const page = await signedInPage(browser, server, ben, look);
  await openPage(page, ids.checklist, names.checklist);
  await editButton(page).click();
  const taken = answerTo(page, "POST", "/api/v1/edit-locks");
  await typeAtTheEnd(page, names.checklist, "Ben adds a line.");
  expect((await taken).ok()).toBe(true);
  const admin = await signInThroughApi(server, ada);
  const { version, target } = await readDocument(admin, ids.checklist);
  const token = (await takeLock(admin, target, true)) ?? "";
  const restored = await admin.client.POST(
    "/api/v1/projects/{project}/documents/{document}/versions/{number}/restore",
    {
      params: { path: { project: DOCUMENTS_PROJECT, document: ids.checklist, number: 1 } },
      body: { version, lock_token: token },
    },
  );
  expect(restored.response.ok).toBe(true);
  await letGo(admin, target, token);
  expect(await textOf(server, ids.checklist)).toBe(checklistTexts[0]);
  // Ben saves, unless his page heard first that the lock is gone; either way it offers to compare.
  if (
    await page
      .getByRole("button", { name: t("common.save"), exact: true })
      .first()
      .isEnabled()
  ) {
    await pressSave(page, names.checklist, "A line more");
  }
  await page.getByRole("button", { name: t("issues.compare-and-save"), exact: true }).click();
  await page.getByRole("button", { name: t("issues.compare-save-mine"), exact: true }).click();
  await expect.poll(() => textOf(server, ids.checklist)).toContain("Ben adds a line.");
  await Promise.all([admin.dispose(), page.context().close()]);
}
