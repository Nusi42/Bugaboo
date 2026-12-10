import { partOf, part, useTopKept } from "@bugaboo/ui";
import { useRef } from "react";

import { editedThing } from "../../../shared/editing/edited-thing.ts";
import { ChangedAfterNote, LongTextNotices, useComparing } from "../../long-text/index.ts";
import { personName } from "../../../shared/person.ts";
import { PageReading } from "../DocumentBodies.tsx";
import { EditorInPlace } from "./EditorInPlace.tsx";
import type { PageActionsProps } from "./PageActions.tsx";
import { ReadingBox } from "./ReadingBox.tsx";
import { UnderToolbarRoom } from "./ToolbarRoom.tsx";

/**
 * The text of a page, read and edited in one place (UX §4.8): the page as the server rendered it, and the first key in
 * it (or *Edit*) opens the editor where it stands, with the same width. While it is edited, the notes of every long
 * text stand above it, and *Compare and save* when the person asks for it.
 */
export function PageBody({ item, page }: PageActionsProps) {
  const { text } = page;
  const kind = text.phase.kind;
  const reading = kind === "reading" || kind === "held";
  const compare = useComparing(text);
  const block = useRef<HTMLDivElement>(null);
  useTopKept(block, reading ? "reading" : "editing");
  return (
    <div ref={block} {...partOf(part.documentPageBody)}>
      <LongTextNotices
        text={text}
        thing={editedThing.page}
        comparing={compare.shown}
        onCompare={compare.open}
        changedAfter={
          <ChangedAfterNote name={personName(item.changed_by)} onCompare={compare.open} />
        }
      />
      {compare.panel}
      {reading ? (
        <UnderToolbarRoom name={item.name}>
          <ReadingBox
            item={item}
            opens={item.may_change && kind === "reading"}
            onOpen={text.open}
          />
        </UnderToolbarRoom>
      ) : (
        <EditorInPlace
          name={item.name}
          text={text}
          fallback={
            <UnderToolbarRoom name={item.name}>
              <div {...partOf(part.documentPageReading)}>
                <PageReading item={item} />
              </div>
            </UnderToolbarRoom>
          }
          issues={item.page?.issues}
        />
      )}
    </div>
  );
}
