import { pixelsOf, scrollBoxOf } from "@bugaboo/ui";
import { useEffect, useRef } from "react";

/** How often a part held at the edge of its box scrolls the box a step, in milliseconds. */
const EDGE_STEP_EVERY_MS = 100;

/** The step `box` scrolls with the pointer at `pointerY`: down near its bottom edge, up near its top edge, else none. */
export function edgeStep(
  { top, bottom }: { readonly top: number; readonly bottom: number },
  pointerY: number,
): number {
  const edge = pixelsOf("size-control");
  if (pointerY > Math.min(bottom, window.innerHeight) - edge) {
    return edge;
  }
  return pointerY < Math.max(top, 0) + edge ? -edge : 0;
}

/** What a held edge scroll needs: the box, where the pointer is, and what to tell after each step. */
interface Held {
  readonly box: HTMLElement;
  readonly pointerY: number;
  readonly onScrolled: () => void;
}

/**
 * Scrolling while a part is dragged (UX §4.10): the pointer near the top or bottom edge of the box the part stands in
 * scrolls that box a step at once and then every 100 ms while it is held there, without moving (each step at once, not
 * smoothly, so the steps add up), until it leaves the edge, the box can go no further, or the drag ends. After each step
 * `onScrolled` is told, so what is dragged follows the content. One helper for every drag that scrolls (the boxes of a
 * dashboard; the calendar can use it too). While `on` is false it does nothing.
 */
export function useEdgeScroll(on: boolean): {
  readonly follow: (box: HTMLElement | null, pointerY: number, onScrolled: () => void) => void;
  readonly stop: () => void;
} {
  const held = useRef<Held | null>(null);
  const timer = useRef<ReturnType<typeof setInterval> | null>(null);
  const stop = (): void => {
    if (timer.current !== null) {
      clearInterval(timer.current);
      timer.current = null;
    }
    held.current = null;
  };
  const step = (): void => {
    const now = held.current;
    const by = now === null ? 0 : edgeStep(now.box.getBoundingClientRect(), now.pointerY);
    const before = now?.box.scrollTop;
    now?.box.scrollBy({ top: by, behavior: "instant" });
    if (now === null || by === 0 || now.box.scrollTop === before) {
      stop();
      return;
    }
    now.onScrolled();
  };
  useEffect(
    () => () => {
      if (timer.current !== null) {
        clearInterval(timer.current);
      }
    },
    [],
  );
  return {
    follow: (box, pointerY, onScrolled) => {
      if (!on || box === null) {
        return;
      }
      held.current = { box, pointerY, onScrolled };
      if (timer.current === null && edgeStep(box.getBoundingClientRect(), pointerY) !== 0) {
        step();
        timer.current = setInterval(step, EDGE_STEP_EVERY_MS);
      }
    },
    stop,
  };
}

/** What a drag of the browser's own (`useDragOf`) does about the edge of the box under the pointer. */
export interface DragEdge {
  /** The drag begins: the pointer is watched until it ends. */
  readonly begin: () => void;
  /** The drag ends, dropped or not. */
  readonly end: () => void;
}

/** Nothing follows the content of a drag of the browser's own: the drop lands where the pointer is. */
function nothingFollows(): void {
  // The part that is dragged is the browser's own picture; it needs no update after a step.
}

/** What the page hears while a drag of the browser's own goes over it. */
interface Heard {
  readonly target: unknown;
  readonly clientY: number;
}

/** The listener of the page for a drag of the browser's own. */
type Over = (event: Heard) => void;

/**
 * The same edge scroll for a drag of the browser's own, whose pointer events stop while it lasts: the `dragover` of the
 * page tells where the pointer is. Browsers differ in what they scroll for a drag that rests at an edge, so every screen
 * that drags with the pointer scrolls the same way, by this helper (the board, the calendar, the layouts).
 */
export function useDragEdgeScroll(): DragEdge {
  const edge = useEdgeScroll(true);
  const listening = useRef<Over | null>(null);
  const over: Over = (event) => {
    const { target } = event;
    edge.follow(
      target instanceof HTMLElement ? scrollBoxOf(target) : null,
      event.clientY,
      nothingFollows,
    );
  };
  const end = (): void => {
    if (listening.current !== null) {
      document.removeEventListener("dragover", listening.current);
      listening.current = null;
    }
    edge.stop();
  };
  useEffect(
    () => () => {
      if (listening.current !== null) {
        document.removeEventListener("dragover", listening.current);
      }
    },
    [],
  );
  return {
    begin: () => {
      end();
      listening.current = over;
      document.addEventListener("dragover", over);
    },
    end,
  };
}
