import { partOf, part } from "@bugaboo/ui";
import { useRef } from "react";

import { PageReading } from "../DocumentBodies.tsx";
import type { DocumentShown } from "../documents.ts";
import { useFirstKeyOpens } from "./first-key.ts";

/**
 * The page as it is read (UX §4.8). A click in it gives it the focus, and the first key typed then opens the editor
 * where the page stands; *Edit* does the same by the keyboard alone.
 */
export function ReadingBox({
  item,
  opens,
  onOpen,
}: {
  readonly item: DocumentShown;
  /** Whether a key opens the editor: the person may change the page and nobody else edits it. */
  readonly opens: boolean;
  readonly onOpen: () => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  useFirstKeyOpens(box, opens, onOpen);
  return (
    <div ref={box} {...partOf(part.documentPageReading)} tabIndex={opens ? -1 : undefined}>
      <PageReading item={item} />
    </div>
  );
}
