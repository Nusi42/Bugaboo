import { dataOf, pageEditPart } from "@bugaboo/api-client";
import { useCallback, useRef, useState } from "react";

import { api } from "../../../shared/api.ts";
import { documentKeys, refreshDocuments } from "../../../shared/document-keys.ts";
import { useLongText, type LongText } from "../../../shared/editing/index.ts";
import { queryClient } from "../../../shared/query-client.ts";
import type { DocumentShown } from "../documents.ts";

/** The text of a page being edited, and the *Change note* that goes with its next save. */
export interface PageText {
  readonly text: LongText;
  /** When the last save of this screen went through, as a moment in time. */
  readonly savedAt: string | null;
  /** Saves the page with this *Change note* (empty for none), under the lock the person holds. */
  readonly saveWithNote: (note: string) => void;
}

/**
 * The text of a page as a long text that is edited under its lock (DOC-01, ADR-0019): the first change takes the lock,
 * drafts are kept in the browser and on the server, and a save makes a new version with its optional *Change note*.
 * It is the controller of every long text, so the notes and *Compare and save* are those of an issue.
 */
export function usePageText(item: DocumentShown): PageText {
  const project = item.project.short_name;
  const note = useRef("");
  const [savedAt, setSavedAt] = useState<string | null>(null);
  const save = useCallback(
    async (input: {
      readonly text: string;
      readonly version: number;
      readonly lockToken: string;
    }) => {
      dataOf(
        await api.client.PUT("/api/v1/projects/{project}/documents/{document}/page", {
          params: { path: { project, document: item.id } },
          body: {
            text: input.text,
            version: input.version,
            lock_token: input.lockToken,
            note: note.current === "" ? null : note.current,
          },
        }),
      );
      note.current = "";
      setSavedAt(new Date().toISOString());
      await refreshDocuments();
    },
    [project, item.id],
  );
  const refresh = useCallback(async () => {
    await queryClient.invalidateQueries({ queryKey: documentKeys.one(project, item.id) });
  }, [project, item.id]);
  const text = useLongText({
    kind: "document",
    id: item.record_id,
    part: pageEditPart,
    saved: item.page?.text ?? "",
    version: item.version,
    save,
    refresh,
  });
  return {
    text,
    savedAt,
    saveWithNote: (given) => {
      note.current = given.trim();
      text.save();
    },
  };
}
