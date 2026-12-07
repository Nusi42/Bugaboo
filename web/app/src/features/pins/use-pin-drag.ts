import type { RefObject } from "react";

import { dragKinds } from "../../shared/drag-kinds.ts";
import { useDragOf, useDropOf } from "../../shared/drop-of.ts";

/**
 * A pin is dragged as a whole onto the place of another (UX §3.1): the props to put on the row, and whether the pin is
 * in hand or the place a pin is over. `Move up` and `Move down` in its menu do the same without the pointer.
 */
export function usePinDrag({
  row,
  key,
  place,
  onDropped,
}: {
  readonly row: Readonly<RefObject<HTMLElement | null>>;
  /** The key of the pin: what a drag carries. */
  readonly key: string;
  /** The place of the pin among the pins shown. */
  readonly place: number;
  /** Another pin was dropped on this one: the key of the dragged pin and the place it is dropped on. */
  readonly onDropped: (dragged: string, to: number) => void;
}) {
  const drag = useDragOf(dragKinds.pin.kind, key, { hasDragButton: true });
  const drop = useDropOf(dragKinds.pin.kind, row, true, (dragged) => {
    onDropped(dragged, place);
  });
  return {
    dragging: drag.isDragging,
    over: drop.isDropTarget,
    props: { ...drag.dragProps, ...drop.dropProps },
  };
}
