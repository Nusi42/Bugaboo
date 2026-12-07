import { useSyncExternalStore } from "react";

import { createStore } from "../../shared/store.ts";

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
