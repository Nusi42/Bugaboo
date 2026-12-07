import { t } from "@bugaboo/messages";
import { Alert, alertTone, partOf, part, ShowMoreOf, useHoldWhileReading } from "@bugaboo/ui";
import { useRef, useState } from "react";

import { messageOf } from "../../shared/errors.ts";
import { entryKind, useFolder } from "./documents.ts";
import { useSection } from "./section.ts";
import { useDropInto } from "./tree-move.ts";
import { TreeRowLine, type TreeRowProps } from "./TreeRowLine.tsx";
import { refusalOf, useHeld, useOpenFolders } from "./tree-state.ts";

/**
 * Whether a dragged thing is over the element now: entering one of its children counts before leaving the element
 * does, so the count stays above nothing while the pointer is anywhere inside.
 */
function usePointedWhileDragging() {
  const count = useRef(0);
  const [pointed, setPointed] = useState(false);
  return {
    pointed,
    onDragEnter: () => {
      count.current += 1;
      setPointed(true);
    },
    onDragLeave: () => {
      count.current = Math.max(0, count.current - 1);
      setPointed(count.current > 0);
    },
  };
}

/**
 * One folder, page or file of the tree. A folder opens to what it holds, and a dragged folder or document can be
 * dropped on it; where that is not allowed it fades, and the reason shows while the pointer is over it.
 */
function Row({ entry, above }: TreeRowProps) {
  const section = useSection();
  const folder = entry.kind === entryKind.folder;
  const open = useOpenFolders(section.project).includes(entry.id);
  const holding = useHeld();
  const refusal = holding !== null && folder ? refusalOf(holding, entry.id, above) : undefined;
  const ref = useRef<HTMLDivElement>(null);
  const drop = useDropInto(ref, entry.id, folder && refusal === undefined);
  const { pointed, onDragEnter, onDragLeave } = usePointedWhileDragging();
  return (
    <li {...partOf(part.column)}>
      <div
        ref={ref}
        {...drop.dropProps}
        {...partOf(part.documentTreeRow, {
          states: [
            section.current === entry.id && "current",
            refusal !== undefined && "faded",
            drop.isDropTarget && "over",
          ],
        })}
      >
        <div onDragEnter={onDragEnter} onDragLeave={onDragLeave}>
          <TreeRowLine entry={entry} above={above} />
        </div>
        {refusal !== undefined && pointed ? (
          <span {...partOf(part.documentTreeReason)}>{refusal}</span>
        ) : null}
      </div>
      {folder && open ? <Branch folder={entry.id} above={[...above, entry.id]} /> : null}
    </li>
  );
}

/** What one folder holds (or the top), a page at a time; nothing counts what the reader does not see. */
export function Branch({
  folder,
  above,
}: {
  readonly folder: string | null;
  readonly above: readonly string[];
}) {
  const section = useSection();
  const { list, entries } = useFolder(section.project, folder);
  useHoldWhileReading(list.isLoading);
  if (list.isError) {
    return <Alert tone={alertTone.danger}>{messageOf(list.error)}</Alert>;
  }
  if (list.isPending) {
    return null;
  }
  if (entries.length === 0) {
    return (
      <p {...partOf(part.documentTreeNote)}>
        {folder === null ? t("documents.none") : t("documents.folder-empty")}
      </p>
    );
  }
  return (
    <>
      <ul {...partOf(part.list, { variants: ["tight", folder !== null && "inset"] })}>
        {entries.map((entry) => (
          <Row key={entry.id} entry={entry} above={above} />
        ))}
      </ul>
      <ShowMoreOf label={t("documents.show-more")} list={list} />
    </>
  );
}
