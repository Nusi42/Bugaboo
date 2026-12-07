import type { SaveState } from "@bugaboo/ui";

import type { LongText } from "./use-long-text.ts";

/**
 * Where the save of a long text stands, in the three words (UX §6): *Saving…*, *Saved* once a save of this screen went
 * through (`savedAt`), and *Not saved yet* when the lock was lost.
 */
export function saveStateOf(text: Pick<LongText, "phase">, savedAt: string | null): SaveState {
  const { phase } = text;
  if (phase.kind === "saving") {
    return "saving";
  }
  if (phase.kind === "lost") {
    return "not-saved";
  }
  return phase.kind === "reading" && savedAt !== null ? "saved" : "idle";
}
