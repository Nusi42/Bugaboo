import { useLayoutEffect, useState, type RefObject } from "react";

/** The box the sidebar's sections scroll in, or the whole sidebar where that is one box (a low window). */
function scrollerOf(list: HTMLElement): HTMLElement | null {
  const middle = list.closest<HTMLElement>('[data-part="sidebar.middle"]');
  if (middle !== null && getComputedStyle(middle).overflowY !== "visible") {
    return middle;
  }
  return list.closest<HTMLElement>("nav");
}

/** How many of the pins fit in the room the sidebar has left, from what is drawn now. */
function fitting(list: HTMLElement, scroller: HTMLElement, total: number): number {
  const rows = [...list.querySelectorAll<HTMLElement>(':scope > [data-part="pinned.row"]')];
  const first = rows[0];
  if (first === undefined) {
    return total;
  }
  const next = rows[1];
  const row = next === undefined ? first.offsetHeight : next.offsetTop - first.offsetTop;
  const fold = list.querySelector<HTMLElement>(':scope > li:not([data-part="pinned.row"])');
  const free = scroller.clientHeight - scroller.scrollHeight;
  // The room the pins would have with no fold row: the free room and the row of the fold, which goes then.
  const slack = free + (fold === null ? 0 : fold.offsetHeight);
  const foldRow = fold === null ? row : fold.offsetHeight;
  if (row <= 0 || (total - rows.length) * row <= slack) {
    return total;
  }
  return Math.max(1, rows.length + Math.floor((slack - foldRow) / row));
}

/**
 * How many pins the sidebar shows before *Show all pinned* (M10-F84): as many as the room left in the sidebar holds,
 * worked out from what is drawn in every frame in which the sidebar or what is in it changes size, never from a fixed
 * number. Before the first measure, and where nothing folds, all of them: the measure comes before the first paint, so
 * nothing is seen to move.
 */
export function usePinsRoom(
  list: Readonly<RefObject<HTMLElement | null>>,
  total: number,
  folds: boolean,
): number {
  const [fit, setFit] = useState(total);
  useLayoutEffect(() => {
    const element = list.current;
    const scroller = element === null ? null : scrollerOf(element);
    const watching = folds && element !== null && scroller !== null;
    const watch = watching
      ? new ResizeObserver(() => {
          setFit(fitting(element, scroller, total));
        })
      : null;
    // The first observation comes before the first paint, so the fold is drawn as it is measured.
    if (watching) {
      watch?.observe(scroller);
      watch?.observe(element);
    }
    return () => {
      watch?.disconnect();
    };
  }, [list, total, folds]);
  return folds ? Math.min(fit, total) : total;
}
