import { t } from "@bugaboo/messages";

import { useNow } from "../use-now.ts";
import { DraftOffered } from "./DraftOffered.tsx";
import type { EditedThing } from "./edited-thing.ts";
import type { LongText } from "./use-long-text.ts";

/** A draft of a long text that was found when the box opened: continue it or throw it away. */
export function OfferedDraft({
  text,
  thing,
}: {
  readonly text: LongText;
  readonly thing: EditedThing;
}) {
  const now = useNow();
  return text.offered === null ? null : (
    <DraftOffered
      found={(when) => t("editing.draft-found", { thing: t(thing), when })}
      savedAt={text.offered.savedAt}
      now={now}
      onContinue={text.continueDraft}
      onDrop={text.dropDraft}
    />
  );
}
