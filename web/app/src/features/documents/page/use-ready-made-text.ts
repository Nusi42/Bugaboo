import { pageEditPart, type Schema } from "@bugaboo/api-client";
import { useCallback, useEffect, useState } from "react";

import { documentKeys } from "../../../shared/document-keys.ts";
import { useLongText, type LongText } from "../../../shared/editing/index.ts";
import { queryClient } from "../../../shared/query-client.ts";
import { saveReadyMadeText } from "../ready-made.ts";

/** The text of a ready-made page being edited, and when this screen last saved it. */
export interface ReadyMadeText {
  readonly text: LongText;
  readonly savedAt: string | null;
}

/**
 * The text of a ready-made page as a long text under its edit lock (DOC-06, ADR-0019), as a page of the documents is:
 * the editor opens at once, the first change takes the lock, and a save makes it the text new pages start from.
 */
export function useReadyMadeText(page: Schema<"ReadyMadePageItem">): ReadyMadeText {
  const [savedAt, setSavedAt] = useState<string | null>(null);
  const save = useCallback(
    async (input: {
      readonly text: string;
      readonly version: number;
      readonly lockToken: string;
    }) => {
      await saveReadyMadeText(page.id, input);
      setSavedAt(new Date().toISOString());
    },
    [page.id],
  );
  const refresh = useCallback(async () => {
    await queryClient.invalidateQueries({ queryKey: documentKeys.readyMadePage(page.id) });
  }, [page.id]);
  const text = useLongText({
    kind: "ready-made-page",
    id: page.record_id,
    part: pageEditPart,
    saved: page.text,
    version: page.version,
    save,
    refresh,
  });
  // The editor stays open: after a save the next change takes the lock again.
  const { open } = text;
  const reading = text.phase.kind === "reading";
  useEffect(() => {
    if (reading) {
      open();
    }
  }, [open, reading]);
  return { text, savedAt };
}
