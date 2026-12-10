import { useLayoutEffect, useState, type RefObject } from "react";

/** The box the sidebar's sections scroll in, or the whole sidebar where that is one box (a low window). */
function scrollerOf(list: HTMLElement): HTMLElement | null {
  const middle = list.closest<HTMLElement>('[data-part="sidebar.middle"]');
  if (middle !== null && getComputedStyle(middle).overflowY !== "visible") {
    return middle;
  }
  return list.closest<HTMLElement>("nav");
}

/** The height of everything in the box, from the top of its first child to the bottom of its last. */
function contentHeight(scroller: HTMLElement): number {
  const first = scroller.firstElementChild;
  const last = scroller.lastElementChild;
  if (first === null || last === null) {
    return 0;
  }
  return last.getBoundingClientRect().bottom - first.getBoundingClientRect().top;
}

/**
 * How many of the pins fit in the room the sidebar has left, worked out from heights and never from overflow, so it
 * grows again when the window does: the room of the pins is the height of the box minus the height of all that is
 * not the list of pins, the way the list is drawn now (its rows and its fold) does not matter.
 */
function fitting(list: HTMLElement, scroller: HTMLElement, total: number): number {
  const rows = [...list.querySelectorAll<HTMLElement>(':scope > [data-part="pinned.row"]')];
  const first = rows[0];
  if (first === undefined) {
    return total;
  }
  const next = rows[1];
  const row = next === undefined ? first.offsetHeight : next.offsetTop - first.offsetTop;
  const fold = list.querySelector<HTMLElement>(':scope > li:not([data-part="pinned.row"])');
  const others = contentHeight(scroller) - list.getBoundingClientRect().height;
  const room = scroller.clientHeight - others;
  // The list's own height with no pin: what is in it besides the rows (the fold, and the gap before it).
  const foldRow = fold === null ? row : fold.offsetHeight;
  const heading =
    list.getBoundingClientRect().height - rows.length * row - (fold === null ? 0 : foldRow);
  const space = room - Math.max(0, heading);
  if (row <= 0 || total * row <= space) {
    return total;
  }
  return Math.max(1, Math.floor((space - foldRow) / row));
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
