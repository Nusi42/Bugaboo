import { useEffect, useState, type RefObject } from "react";

/** What the hold of a box is told: what it measures, whether its first read is in, and what the box is. */
export interface HeldSpanInput {
  /** The element that holds what the box shows, as tall as that is (it is never cut itself). */
  readonly inner: Readonly<RefObject<HTMLElement | null>>;
  /** The read of the box is in: its content stands. */
  readonly ready: boolean;
  /** What the box shows: another kind, field or search is another content, held from its own first read. */
  readonly shows: string;
}

/** What the box is held at, and whether what it holds is more than that. */
export interface HeldSpan {
  /** The height in pixels the first read gave the content; none before it. */
  readonly held: number | null;
  /** A later read holds more than the held height: the rest is cut off. */
  readonly overflowing: boolean;
}

/** The height the first read of a box gave, and for which content. */
interface Held {
  readonly shows: string;
  readonly height: number;
}

/**
 * Holds a box of a dashboard at the height its first read gave it (UX §6.4, M10-F131): a later read that holds more
 * (the window gets the focus again, a save) does not grow the box nor move the boxes under it, and the box does not
 * scroll on its own either (one way to scroll, UX §6.5). A box that is changed to show something else is held anew.
 * The size of the content is watched by the browser, which tells it after the page is drawn, never in the middle of it.
 */
export function useHeldSpan({ inner, ready, shows }: HeldSpanInput): HeldSpan {
  const [held, setHeld] = useState<Held | null>(null);
  const [tall, setTall] = useState(0);
  useEffect(() => {
    const element = inner.current;
    if (element === null) {
      return () => {};
    }
    // Observing again tells the size at once, so the first read is measured when it comes in.
    const watch = new ResizeObserver(() => {
      if (!ready) {
        return;
      }
      const height = element.offsetHeight;
      setTall(height);
      // The first read of this box: the content stands as tall as it is.
      setHeld((first) => (first?.shows === shows ? first : { shows, height }));
    });
    watch.observe(element);
    return () => {
      watch.disconnect();
    };
  }, [inner, ready, shows]);
  const height = held?.shows === shows ? held.height : null;
  return { held: height, overflowing: height !== null && tall > height };
}
