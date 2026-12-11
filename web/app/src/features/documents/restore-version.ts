import {
  dataOf,
  letGoOfEditLock,
  newEditorId,
  pageEditPart,
  takeEditLock,
} from "@bugaboo/api-client";

import { api } from "../../shared/api.ts";
import type { HeldBySomebody } from "../../shared/editing/long-text-model.ts";
import type { DocumentShown } from "./documents.ts";

/** Somebody else is editing the page, so a version cannot be restored now: who, and since when. */
export class PageBeingEdited extends Error {
  readonly held: HeldBySomebody;

  constructor(held: HeldBySomebody) {
    super("the page is being edited");
    this.held = held;
  }
}

/** A version of a page is restored under the edit lock of the page, as a save is; the lock is held only for that. */
async function underPageLock<T>(
  page: DocumentShown,
  run: (token?: string) => Promise<T>,
): Promise<T> {
  const target = { record: { kind: "document", id: page.record_id }, part: pageEditPart } as const;
  const taken = await takeEditLock(api.client, target, newEditorId());
  if (taken.kind !== "taken") {
    throw new PageBeingEdited(taken);
  }
  try {
    return await run(taken.lock_token);
  } finally {
    await letGoOfEditLock(api.client, target, taken.lock_token);
  }
}

/**
 * *Restore*: a new version is made from the old one (`Restored from version 5`); nothing is lost. A file is restored at
 * once, keeping the lock its holder asks to keep; a page under its edit lock. The server judges every part of it.
 */
export function restoreVersion(
  project: string,
  document: DocumentShown,
  number: number,
): Promise<DocumentShown> {
  const restore = async (token?: string) =>
    dataOf(
      await api.client.POST(
        "/api/v1/projects/{project}/documents/{document}/versions/{number}/restore",
        {
          params: { path: { project, document: document.id, number } },
          body: {
            version: document.version,
            ...(token === undefined ? {} : { lock_token: token }),
            ...(document.lock?.mine === true ? { keep_locked: true } : {}),
          },
        },
      ),
    );
  if (document.kind !== "page") {
    return restore();
  }
  return underPageLock(document, restore);
}
