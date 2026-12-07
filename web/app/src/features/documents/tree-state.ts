import { t } from "@bugaboo/messages";
import { useSyncExternalStore } from "react";

import { createStore } from "../../shared/store.ts";
import type { Entry } from "./documents.ts";

/**
 * The folders of the tree that are open, by project: kept while the person works, so a folder opened once stays open
 * when another page is chosen (UX §4.8). What a folder holds is kept in the query cache the same way.
 */
const opened = createStore<Readonly<Record<string, readonly string[]>>>({});

/** No folder is open yet. */
const noneOpen: readonly string[] = [];

/** The open folders of a project. */
export function useOpenFolders(project: string): readonly string[] {
  return useSyncExternalStore(opened.subscribe, () => opened.snapshot()[project] ?? noneOpen);
}

/** Opens a folder, or closes it when it is open. */
export function toggleFolder(project: string, folder: string): void {
  const now = opened.snapshot()[project] ?? noneOpen;
  opened.replace({
    ...opened.snapshot(),
    [project]: now.includes(folder) ? now.filter((one) => one !== folder) : [...now, folder],
  });
}

/** Opens the folders a document is in, so the tree shows where it is; the folders open already stay open. */
export function openFolders(project: string, folders: readonly string[]): void {
  const now = opened.snapshot()[project] ?? noneOpen;
  const missing = folders.filter((folder) => !now.includes(folder));
  if (missing.length > 0) {
    opened.replace({ ...opened.snapshot(), [project]: [...now, ...missing] });
  }
}

/** What is being dragged in the tree: the folder or document and the folder it is in now (`null` at the top). */
export interface Held {
  readonly entry: Entry;
  readonly parent: string | null;
}

const held = createStore<Held | null>(null);

/** What is being dragged now, if anything. */
export function useHeld(): Held | null {
  return useSyncExternalStore(held.subscribe, held.snapshot);
}

/** A drag begins, or ends (`null`). */
export function hold(next: Held | null): void {
  held.replace(next);
}

/**
 * Why what is held may not be dropped on a folder (or the top, `null`), or nothing when it may: a folder cannot go into
 * itself or a folder inside it, and a drop where it is already moves nothing. `above` are the folders the target is
 * in, from the top; the server judges every move again (rights, *Restricted*).
 */
export function refusalOf(
  holding: Held,
  target: string | null,
  above: readonly string[],
): string | undefined {
  if (target === holding.parent) {
    return t("documents.drop-same");
  }
  if (target === holding.entry.id || above.includes(holding.entry.id)) {
    return t("error.document.into-itself");
  }
  return undefined;
}
