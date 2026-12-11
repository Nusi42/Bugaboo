import { t } from "@bugaboo/messages";

import { messageOf } from "../../shared/errors.ts";
import { undoStore } from "../../shared/optimistic-undo.ts";
import { entryKind } from "./documents.ts";
import { lockCalls } from "./file-lock.ts";
import type { RowAction } from "./row-actions.ts";

/** Where the entry stands among the others in the menu of a row. */
const ORDER = 40;

/** Tells a refusal where *Undo* would stand, as the other entries of the menu do. */
async function tell(work: () => Promise<void>): Promise<void> {
  try {
    await work();
  } catch (error) {
    undoStore.offer({ message: messageOf(error) });
  }
}

/**
 * *Lock for editing* of a file, or *Unlock* of one's own lock, with the same calls as the panel of the file (`lockCalls`).
 * The rows of the tree and the open file both know the lock, so only what applies is offered; the server still judges
 * every call.
 */
export const lockAction: RowAction = {
  id: "lock",
  order: ORDER,
  actionOf: ({ project, entry, mayChange }) => {
    if (entry.kind !== entryKind.file || !mayChange) {
      return null;
    }
    const calls = lockCalls(project, entry.id);
    if (entry.lock?.mine === true) {
      return {
        id: "unlock",
        label: t("documents.lock.unlock"),
        onAction: () => {
          void tell(calls.end);
        },
      };
    }
    return entry.lock === null || entry.lock === undefined
      ? {
          id: "lock",
          label: t("documents.lock.lock"),
          onAction: () => {
            void tell(() => calls.take(entry.version));
          },
        }
      : null;
  },
};
