import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";

import { api } from "../../shared/api.ts";
import { refreshDocuments } from "../../shared/document-keys.ts";
import { messageOf } from "../../shared/errors.ts";
import { undoStore } from "../../shared/optimistic-undo.ts";
import type { RowContext } from "./row-actions.ts";

/** Takes a folder or document out of the trash again, as *Undo* asks; a refusal is told where *Undo* was offered. */
async function bringBack(project: string, id: string): Promise<void> {
  try {
    dataOf(
      await api.client.POST("/api/v1/projects/{project}/documents/{document}/restore", {
        params: { path: { project, document: id } },
      }),
    );
    await refreshDocuments();
  } catch (error) {
    undoStore.offer({ message: messageOf(error) });
  }
}

/**
 * *Delete* of a folder or a document: it goes into the trash with what it holds at once, and *Undo* brings it back
 * (UX §6: a reversible action asks no question). A refusal (a lock of somebody else, a change made meanwhile) is told in
 * the place *Undo* would stand.
 */
export async function deleteEntry({
  project,
  entry,
}: Pick<RowContext, "project" | "entry">): Promise<void> {
  try {
    dataOf(
      await api.client.DELETE("/api/v1/projects/{project}/documents/{document}", {
        params: { path: { project, document: entry.id } },
      }),
    );
    undoStore.offer({
      message: t("documents.deleted", { name: entry.name }),
      name: entry.name,
      undo: () => {
        void bringBack(project, entry.id);
      },
    });
    await refreshDocuments();
  } catch (error) {
    undoStore.offer({ message: messageOf(error) });
  }
}
