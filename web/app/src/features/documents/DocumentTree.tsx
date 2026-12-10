import { t } from "@bugaboo/messages";
import { Alert, alertTone, Announce, partOf, part } from "@bugaboo/ui";
import { useRef } from "react";

import { useDropInto } from "./tree-move.ts";
import { useTreeNote } from "./tree-notes.ts";
import { Branch } from "./TreeRows.tsx";
import { refusalOf, useHeld } from "./tree-state.ts";

/**
 * The tree of a project's documents (UX §4.8): its folders first, then its pages and files, by name, as the server
 * sorts them; a folder opens to what it holds, read when it is first opened, and the open document is marked. A
 * folder or document is moved by dragging it onto a folder, or onto the tree itself for the top, and by *Move to …*.
 */
export function DocumentTree() {
  const ref = useRef<HTMLElement>(null);
  const holding = useHeld();
  const note = useTreeNote();
  const refusal = holding === null ? undefined : refusalOf(holding, null, []);
  const drop = useDropInto(ref, null, refusal === undefined);
  return (
    <nav
      ref={ref}
      {...drop.dropProps}
      {...partOf(part.documentTree, { states: [drop.isDropTarget && "over"] })}
      aria-label={t("documents.tree-label")}
    >
      {note.refused === undefined ? null : <Alert tone={alertTone.danger}>{note.refused}</Alert>}
      <Announce>{note.moved}</Announce>
      <Branch folder={null} above={[]} />
    </nav>
  );
}
