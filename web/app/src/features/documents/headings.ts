import { useLayoutEffect, useSyncExternalStore, type RefObject } from "react";

import { createStore } from "../../shared/store.ts";

/** A heading of the page that is open, for *On this page*: its words, its level and where it stands. */
export interface Heading {
  readonly text: string;
  /** 1 to 4, as the page's headings go (the editor offers no deeper one). */
  readonly level: number;
  readonly element: HTMLElement;
  /** Its place among the headings of the page: the same words can head two places. */
  readonly place: number;
}

/** The headings a page may have, as the renderer writes them. */
const headingTags = "h1, h2, h3, h4";

const headings = createStore<readonly Heading[]>([]);

/**
 * Reads the headings of the page drawn in `ref` whenever its text changes, so *On this page* lists them; a page that
 * is not drawn any more leaves none behind.
 */
export function useReportHeadings(
  ref: Readonly<RefObject<HTMLElement | null>>,
  text: string,
): void {
  useLayoutEffect(() => {
    // An empty page has no headings; the text is what changes them.
    const found =
      text === "" ? [] : [...(ref.current?.querySelectorAll<HTMLElement>(headingTags) ?? [])];
    headings.replace(
      found.map((element, place) => ({
        text: element.textContent,
        level: Number(element.tagName.slice(1)),
        element,
        place,
      })),
    );
    return () => {
      headings.replace([]);
    };
  }, [ref, text]);
}

/** The headings of the page that is open. */
export function useHeadings(): readonly Heading[] {
  return useSyncExternalStore(headings.subscribe, headings.snapshot);
}
