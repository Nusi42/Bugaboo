import type { RefObject } from "react";

import { dragKinds } from "../../shared/drag-kinds.ts";
import { useDropOf } from "../../shared/drop-of.ts";
import { useSection } from "./section.ts";
import { changeDocument } from "./documents.ts";
import { hold, useHeld } from "./tree-state.ts";
import { announceMoved, tellRefused } from "./tree-notes.ts";

/**
 * What a drop on a folder of the tree does (or on the top, `null`): moves what is held there, as *Move to …* does. A
 * refusal of the server (*Restricted*, a name the folder holds) is said above the tree.
 */
export function useMoveTo(): (folder: string | null) => void {
  const section = useSection();
  const holding = useHeld();
  return (folder) => {
    if (holding === null) {
      return;
    }
    hold(null);
    changeDocument(section.project, holding.entry, { folder }).then(
      () => {
        announceMoved(holding.entry.name);
      },
      (error: unknown) => {
        tellRefused(error);
      },
    );
  };
}

/**
 * Makes `ref` a place of the tree where a dragged folder or document is dropped into `folder` (`null`, the top), while
 * it is `allowed` there.
 */
export function useDropInto(
  ref: Readonly<RefObject<HTMLElement | null>>,
  folder: string | null,
  allowed: boolean,
) {
  const move = useMoveTo();
  return useDropOf(dragKinds.document.kind, ref, allowed, () => {
    move(folder);
  });
}
