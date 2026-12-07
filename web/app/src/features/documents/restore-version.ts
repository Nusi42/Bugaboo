import { dataOf } from "@bugaboo/api-client";

import { api } from "../../shared/api.ts";
import type { DocumentShown } from "./documents.ts";

/** The part of a page that its edit lock is on. */
const PAGE_PART = "page";

/** A version of a page is restored under the edit lock of the page, as a save is; the lock is held only for that. */
async function underPageLock<T>(
  page: DocumentShown,
  run: (token?: string) => Promise<T>,
): Promise<T> {
  const target = {
    record: { kind: "document", id: page.record_id },
    part: PAGE_PART,
  } as const;
  const taken = dataOf(
    await api.client.POST("/api/v1/edit-locks", {
      body: { target, editor_id: crypto.randomUUID() },
    }),
  );
  if (taken.kind !== "taken") {
    // Somebody is editing the page: the server's own refusal tells who, so the restore asks and is refused.
    return run();
  }
  try {
    return await run(taken.lock_token);
  } finally {
    await api.client.POST("/api/v1/edit-locks/let-go", {
      body: { target, lock_token: taken.lock_token },
    });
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
