import { useLayout } from "@bugaboo/ui";
import { useEffect, useRef } from "react";

import { onShowSearchSheet } from "../../shared/search-sheet.ts";
import { useShortcuts } from "../../shared/use-shortcuts.ts";

/** The box of Advanced search, the words box of Simple search, and the first button when the bar has neither. */
const boxSelector = "textarea";
const wordsSelector = "input:not(:disabled)";
const buttonSelector = "button";

/**
 * The key `/` goes to the search bar (UX design section 6.2): to the box in Advanced search, to
 * the words box in Simple search, to the first button otherwise. On a phone the bar is one button that opens a sheet, so the key
 * opens it. Gives the reference of the element that holds the bar.
 */
export function useSearchKey(openSheet: () => void) {
  const container = useRef<HTMLDivElement>(null);
  const layout = useLayout();
  // A note about a mistake, far from the bar, can ask for the sheet too.
  useEffect(() => onShowSearchSheet(openSheet), [openSheet]);
  useShortcuts({
    "focus-search-bar": () => {
      if (layout === "phone") {
        openSheet();
        return;
      }
      const bar = container.current;
      const target =
        bar?.querySelector<HTMLElement>(boxSelector) ??
        bar?.querySelector<HTMLElement>(wordsSelector) ??
        bar?.querySelector<HTMLElement>(buttonSelector);
      // The key `/` asks for the search bar: the page scrolls to it where it is out of view (UX §6.4).
      target?.focus();
    },
  });
  return container;
}
