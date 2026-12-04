import { t } from "@bugaboo/messages";
import { Button, buttonLook, composing, SearchField, partOf, part, inPlace } from "@bugaboo/ui";
import { useEffect, useRef, type KeyboardEvent } from "react";

import { keyWord } from "./key-words.ts";
import { Keys } from "./Keys.tsx";
import { closeOverlay } from "./overlay-state.ts";

/** The key that closes the window, shown on the button that closes it. */
const closeKey = "Escape";

/** Esc closes the dialog, also with something typed: the box would clear its text first, and the person has to press twice. */
function closeOnEscape(event: KeyboardEvent<HTMLElement>): void {
  // A key that ends the composing of a letter (Japanese, Chinese) is not an Esc for the dialog.
  if (event.key === "Escape" && !composing(event.nativeEvent)) {
    event.preventDefault();
    event.stopPropagation();
    closeOverlay();
  }
}

export interface QuickSearchHeadProps {
  readonly query: string;
  readonly onQuery: (query: string) => void;
}

/**
 * The head of quick search (UX §6.2): the box is the head, big and without a frame, its name for
 * screen readers only. Esc closes the window; the same key, drawn at the end, is the button that
 * closes it, which a phone without Esc presses.
 */
export function QuickSearchHead({ query, onQuery }: QuickSearchHeadProps) {
  const field = useRef<HTMLDivElement>(null);
  // The dialog is made for typing: the box has the focus as soon as it appears.
  useEffect(() => {
    field.current?.querySelector("input")?.focus(inPlace);
  }, []);
  return (
    <div {...partOf(part.quickSearchHead)}>
      <div ref={field} {...partOf(part.shellFill)} onKeyDownCapture={closeOnEscape}>
        <SearchField
          label={t("search.label")}
          hideLabel
          placeholder={t("search.placeholder")}
          clearLabel={t("search.clear")}
          value={query}
          onChange={onQuery}
        />
      </div>
      <Button
        look={buttonLook.quiet}
        aria-label={t("search.close-key", { key: keyWord(closeKey) })}
        onPress={closeOverlay}
      >
        <Keys sequence={closeKey} />
      </Button>
    </div>
  );
}
