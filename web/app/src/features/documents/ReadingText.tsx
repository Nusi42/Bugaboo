import type { SafeHtml, Schema } from "@bugaboo/api-client";
import { MarkdownView, StatusPill } from "@bugaboo/ui";
import { useLayoutEffect, useRef, useState, useSyncExternalStore, type RefObject } from "react";
import { createPortal } from "react-dom";

import { createStore } from "../../shared/store.ts";

/** Where the renderer marks an issue ID that is a chip for the reader (`bb-markdown`, `data-kind`). */
const CHIP_IDS = '[data-kind="issue-id"]';

/** The place after the ID of a chip where its status and title are drawn, with the issue it names. */
interface ChipPlace {
  readonly slot: HTMLElement;
  readonly issue: Schema<"IssueRef">;
  /** Its place among the chips of the page: an issue can be named twice. */
  readonly place: number;
}

/** Finds the IDs of chips in the text drawn in `box` and puts a place after each, for its status and title. */
function useChipPlaces(
  box: Readonly<RefObject<HTMLElement | null>>,
  issues: readonly Schema<"IssueRef">[],
): readonly ChipPlace[] {
  // The places are found in the HTML after it is drawn and kept outside React, as the editor keeps its chips.
  const [store] = useState(() => createStore<readonly ChipPlace[]>([]));
  const places = useSyncExternalStore(store.subscribe, store.snapshot);
  useLayoutEffect(() => {
    const byId = new Map(issues.map((issue) => [issue.readable_id, issue]));
    const found = [...(box.current?.querySelectorAll<HTMLElement>(CHIP_IDS) ?? [])].flatMap(
      (id, place) => {
        const issue = byId.get(id.textContent);
        if (issue === undefined) {
          return [];
        }
        const slot = document.createElement("span");
        id.after(slot);
        return [{ slot, issue, place }];
      },
    );
    store.replace(found);
    return () => {
      for (const each of found) {
        each.slot.remove();
      }
    };
  }, [box, issues, store]);
  return places;
}

/**
 * The text of a page that is read, with its chips (DOC-04, UX §4.8): after each issue ID the server made a chip for,
 * its status and title, as the editor draws them. They come with the page in one answer and are drawn before the page
 * is shown, so nothing moves. An ID the reader does not see is plain text in the HTML and gets nothing.
 */
export function ReadingText({
  html,
  issues,
}: {
  readonly html: SafeHtml;
  /** The issues of the chips, which come with each new HTML of the page: the places are found again then. */
  readonly issues: readonly Schema<"IssueRef">[];
}) {
  const box = useRef<HTMLDivElement>(null);
  const places = useChipPlaces(box, issues);
  return (
    <div ref={box}>
      <MarkdownView html={html} />
      {places.map((place) =>
        place.issue.status === undefined || place.issue.status === null
          ? null
          : createPortal(
              <>
                <StatusPill
                  group={place.issue.status.status_group}
                  label={place.issue.status.name}
                />
                {place.issue.title}
              </>,
              place.slot,
              String(place.place),
            ),
      )}
    </div>
  );
}
