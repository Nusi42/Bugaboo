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

/** The headings last read, with the page they were read from. */
interface Read {
  readonly page: string;
  readonly headings: readonly Heading[];
}

const read = createStore<Read>({ page: "", headings: [] });

/** No heading: a page not read yet. */
const none: readonly Heading[] = [];

/**
 * Reads the headings of the page drawn in `ref` whenever its text changes, so *On this page* lists them. They stay
 * while the page is edited, so the side does not change under the editor (UX §6.4).
 */
export function useReportHeadings(
  ref: Readonly<RefObject<HTMLElement | null>>,
  page: string,
  text: string,
): void {
  useLayoutEffect(() => {
    // An empty page has no headings; the text is what changes them.
    const found =
      text === "" ? [] : [...(ref.current?.querySelectorAll<HTMLElement>(headingTags) ?? [])];
    read.replace({
      page,
      headings: found.map((element, place) => ({
        text: element.textContent,
        level: Number(element.tagName.slice(1)),
        element,
        place,
      })),
    });
  }, [ref, page, text]);
}

/** The headings of the page with this address, as last read. */
export function useHeadings(page: string): readonly Heading[] {
  const last = useSyncExternalStore(read.subscribe, read.snapshot);
  return last.page === page ? last.headings : none;
}
