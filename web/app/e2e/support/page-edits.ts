import { dataOf } from "@bugaboo/api-client";
import { expect } from "@playwright/test";

import type { ApiSession } from "./accounts.ts";
import { answerOf } from "./crowd-plan.ts";
import { DOCUMENTS_PROJECT } from "./documents.ts";

// The edits of a page through the API, as the editor sends them (DOC-02, DOC-07): read the page, take its edit lock,
// save under the lock on the version read, let the lock go. Every test of pages builds on these, the crowd of ten
// people and the scenes alike.

/** What the edit lock of a page names. */
export interface PageTarget {
  readonly record: { readonly kind: "document"; readonly id: string };
  readonly part: "page";
}

/** The version of a document of WEB, what the edit lock of a page names and the text of a page. */
export async function readDocument(
  session: ApiSession,
  document: string,
): Promise<{ readonly version: number; readonly target: PageTarget; readonly text?: string }> {
  const read = dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project: DOCUMENTS_PROJECT, document } },
    }),
  );
  return {
    version: read.version,
    target: { record: { kind: "document", id: read.record_id }, part: "page" },
    ...(read.page === undefined || read.page === null ? {} : { text: read.page.text }),
  };
}

/** The edit lock of a page for a tab of its own: its token, or none while somebody else holds it. */
export async function takeLock(
  session: ApiSession,
  target: PageTarget,
  anyway = false,
): Promise<string | undefined> {
  const body = { target, editor_id: crypto.randomUUID() };
  const taken = anyway
    ? await session.client.POST("/api/v1/edit-locks/edit-anyway", { body })
    : await session.client.POST("/api/v1/edit-locks", { body });
  const answer = dataOf(taken);
  return answer.kind === "taken" ? (answer.lock_token ?? undefined) : undefined;
}

/** Lets go of the edit lock of a page; somebody may have taken it over already. */
export async function letGo(session: ApiSession, target: PageTarget, token: string): Promise<void> {
  await session.client.POST("/api/v1/edit-locks/let-go", { body: { target, lock_token: token } });
}

/** What the server answered to a save of a page: the version it kept, or the code of its refusal. */
export type SaveAnswer = { readonly kept: number } | { readonly refused: string };

/** Saves a text into a page under a lock on a version, with the change note if one is given. */
export async function saveUnder(
  session: ApiSession,
  page: string,
  { version, token }: { readonly version: number; readonly token: string },
  text: string,
  note?: string,
): Promise<SaveAnswer> {
  const request = session.client.PUT("/api/v1/projects/{project}/documents/{document}/page", {
    params: { path: { project: DOCUMENTS_PROJECT, document: page } },
    body: { version, lock_token: token, text, ...(note === undefined ? {} : { note }) },
  });
  const code = await answerOf(request);
  return code === "kept" ? { kept: dataOf(await request).version } : { refused: code };
}

/** The versions of a document of WEB, newest first. */
export async function versionsOf(session: ApiSession, document: string) {
  return dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents/{document}/versions", {
      params: { path: { project: DOCUMENTS_PROJECT, document } },
    }),
  ).items;
}

/**
 * Saves a new version of a page of WEB as a person does: takes its edit lock, saves under the lock with the note, lets the
 * lock go. Gives the version of the page after the save.
 */
export async function savePage(
  session: ApiSession,
  page: string,
  text: string,
  note?: string,
): Promise<number> {
  const { version, target } = await readDocument(session, page);
  const token = await takeLock(session, target);
  if (token === undefined) {
    throw new Error("the page is held by somebody else");
  }
  const answer = await saveUnder(session, page, { version, token }, text, note);
  await letGo(session, target, token);
  if ("refused" in answer) {
    throw new Error(`the save was refused: ${answer.refused}`);
  }
  return answer.kept;
}

/** Takes the edit lock of a page of WEB as the person behind `session` and keeps it: somebody is editing the page. */
export async function holdPageEditLock(session: ApiSession, page: string): Promise<void> {
  const { target } = await readDocument(session, page);
  expect(await takeLock(session, target)).toBeDefined();
}
