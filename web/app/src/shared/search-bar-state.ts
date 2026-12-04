import { useSyncExternalStore } from "react";

/**
 * What the search bar and the list under it tell each other without knowing each other (ODR, as
 * `search-sheet.ts`): the list asks for the help of the bar, and the bar says while the person types
 * at the end of the text of Advanced search, so the note of the last search waits until the box is
 * left or the cursor moves away from the end (UX §4.3).
 */
const helpListeners = new Set<() => void>();
const typingListeners = new Set<() => void>();
let typing = false;

/** Opens the help of the search bar, if the page has one. */
export function showSearchHelp(): void {
  for (const listener of helpListeners) {
    listener();
  }
}

/** Calls `listener` whenever the help is asked for; returns what stops it. */
export function onShowSearchHelp(listener: () => void): () => void {
  helpListeners.add(listener);
  return () => {
    helpListeners.delete(listener);
  };
}

/** The person started or stopped typing at the end of the text of Advanced search. */
export function setAdvancedTyping(now: boolean): void {
  if (now !== typing) {
    typing = now;
    for (const listener of typingListeners) {
      listener();
    }
  }
}

function subscribe(listener: () => void): () => void {
  typingListeners.add(listener);
  return () => {
    typingListeners.delete(listener);
  };
}

/** Whether the person types at the end of the text of Advanced search now. */
export function useAdvancedTyping(): boolean {
  return useSyncExternalStore(subscribe, () => typing);
}
