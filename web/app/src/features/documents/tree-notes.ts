import { t } from "@bugaboo/messages";
import { useSyncExternalStore } from "react";

import { messageOf } from "../../shared/errors.ts";
import { createStore } from "../../shared/store.ts";

/** What the tree says after a drop: that it moved, for screen readers, or why the server refused it. */
export interface TreeNote {
  readonly moved: string | undefined;
  readonly refused: string | undefined;
}

const nothing: TreeNote = { moved: undefined, refused: undefined };

const note = createStore<TreeNote>(nothing);

/** What the tree says now. */
export function useTreeNote(): TreeNote {
  return useSyncExternalStore(note.subscribe, note.snapshot);
}

/** A drop moved the folder or document of this name. */
export function announceMoved(name: string): void {
  note.replace({ moved: t("documents.moved", { name }), refused: undefined });
}

/** The server refused a drop: its words stay above the tree until the next drop. */
export function tellRefused(error: unknown): void {
  note.replace({ moved: undefined, refused: messageOf(error) });
}
