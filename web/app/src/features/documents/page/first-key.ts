import { useEffect, type RefObject } from "react";

import { doNothing } from "../../../shared/do-nothing.ts";

/** Whether a key types something: a letter, a digit or a sign, with no key that makes it a shortcut. */
function types(event: KeyboardEvent): boolean {
  return event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey;
}

/**
 * The first key typed in the page that is read opens the editor (UX §4.8): reading and editing are one page. Keys that
 * type nothing (*Tab*, the arrows, a shortcut) keep their own meaning.
 */
export function useFirstKeyOpens(
  ref: Readonly<RefObject<HTMLElement | null>>,
  enabled: boolean,
  open: () => void,
): void {
  useEffect(() => {
    const element = ref.current;
    if (element === null || !enabled) {
      return doNothing;
    }
    const opening = (event: KeyboardEvent) => {
      if (types(event)) {
        event.preventDefault();
        open();
      }
    };
    element.addEventListener("keydown", opening);
    return () => {
      element.removeEventListener("keydown", opening);
    };
  }, [ref, enabled, open]);
}
