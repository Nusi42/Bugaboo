import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";

import { doNothing } from "./do-nothing.ts";
import { useScrollUnderHead } from "./drag-under-head.ts";
import { useSizesOn, type RunTimeSize } from "./height-variable.ts";
import { IconButton } from "./IconButton.tsx";
import { iconName } from "./icons.ts";
import { PaneHeadContext, paneLook, useOnPaper, type PaneLook } from "./pane-head.ts";
import { partOf } from "./parts.ts";
import { part } from "./tokens.ts";

export interface PaneWithHeadProps {
  /**
   * What stands above the boxes of the pane: the title, the toolbar, notices (none where the parts of the page put all of
   * it into the slots of the head). Its first line is what it folds to.
   */
  readonly head: ReactNode;
  /** Whether the head folds over the boxes (a computer) or stands in the page above them. */
  readonly look: PaneLook;
  /** The boxes of the pane: each starts under the whole head, and the first two fold it as they scroll. */
  readonly children: ReactNode;
  /** The words of the button on the folded head that opens it again (*Show the tools*). */
  readonly unfold: string;
}

/** The focus that the keyboard shows: a control reached with the keyboard, not one pressed with the pointer. */
const KEYBOARD_FOCUS = ":focus-visible";

/**
 * Whether a control in the element has the focus of the keyboard: while it has, the head is whole, so what has the
 * focus shows (UX §6.5).
 */
function useKeyboardFocusIn(ref: Readonly<RefObject<HTMLElement | null>>): boolean {
  const [held, setHeld] = useState(false);
  useEffect(() => {
    const element = ref.current;
    if (element === null) {
      return doNothing;
    }
    const look = (): void => {
      const active = document.activeElement;
      setHeld(active !== null && element.contains(active) && active.matches(KEYBOARD_FOCUS));
    };
    element.addEventListener("focusin", look);
    element.addEventListener("focusout", look);
    return () => {
      element.removeEventListener("focusin", look);
      element.removeEventListener("focusout", look);
    };
  }, [ref]);
  return held;
}

/** What the button on a folded head knows: whether the head is folded, and whether the button opened it. */
interface Unfolding {
  readonly folded: boolean;
  readonly opened: boolean;
  readonly toggle: () => void;
}

/**
 * Whether the head is folded by the scroll of its boxes (it is lower than its whole content), and the button that opens
 * it again (UX §6.5). Opened, the head stays whole until a box of the pane scrolls again, which folds it as before.
 */
function useUnfolding(
  pane: Readonly<RefObject<HTMLElement | null>>,
  top: Readonly<RefObject<HTMLElement | null>>,
  whole: Readonly<RefObject<HTMLElement | null>>,
  on: boolean,
): Unfolding {
  const [folded, setFolded] = useState(false);
  const [opened, setOpened] = useState(false);
  useEffect(() => {
    const element = pane.current;
    if (element === null || !on) {
      return doNothing;
    }
    return watchFolding(element, () => ({ head: top.current, content: whole.current }), {
      onFolded: setFolded,
      onScrolled: () => {
        setOpened(false);
      },
    });
  }, [pane, top, whole, on]);
  const toggle = useCallback(() => {
    setOpened((now) => !now);
  }, []);
  return { folded, opened, toggle };
}

/**
 * Tells whether the head of a pane is folded: when the pane is first drawn (a scroll the page restored included), when
 * it changes its size and after each scroll of its boxes. The head folds by the scroll timeline, which the browser
 * moves in the frame after the scroll: it is measured there, not in the scroll event, where it still has its height
 * from before. Gives the way to stop.
 */
function watchFolding(
  pane: HTMLElement,
  parts: () => { readonly head: HTMLElement | null; readonly content: HTMLElement | null },
  tell: { readonly onFolded: (folded: boolean) => void; readonly onScrolled: () => void },
): () => void {
  // Whether the last scroll brought a box of the pane back to its top, which opens the head.
  let atTop = false;
  const measure = (): void => {
    const { head, content } = parts();
    const now =
      (head?.getBoundingClientRect().height ?? 0) + 0.5 <
      (content?.getBoundingClientRect().height ?? 0);
    if (!now && atTop && head !== null) {
      keepFocusInHead(head, content);
    }
    tell.onFolded(now);
  };
  let frame = requestAnimationFrame(measure);
  const later = (): void => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(measure);
  };
  const look = (event: { readonly target: unknown }): void => {
    atTop = event.target instanceof HTMLElement && event.target.scrollTop <= 0;
    tell.onScrolled();
    later();
  };
  const resized = new ResizeObserver(later);
  resized.observe(pane);
  pane.addEventListener("scroll", look, { capture: true, passive: true });
  return () => {
    cancelAnimationFrame(frame);
    resized.disconnect();
    pane.removeEventListener("scroll", look, { capture: true });
  };
}

/**
 * The head opened by scrolling to the top while its button had the focus: the button goes, so the focus goes to the
 * first control of the head instead of the page.
 */
function keepFocusInHead(head: HTMLElement, content: HTMLElement | null): void {
  const unfold = head.querySelector(`[data-part='${part.paneHeadUnfold}']`);
  if (unfold === null || !unfold.contains(document.activeElement)) {
    return;
  }
  content
    ?.querySelector<HTMLElement>("button:not(:disabled), a[href], input, select, textarea")
    ?.focus();
}

/**
 * The button on the folded head that opens it again, at the end of its first line: an icon, so the line keeps nearly all
 * its room, with its words as its name and its hint.
 */
function UnfoldButton({
  unfolding,
  label,
}: {
  readonly unfolding: Unfolding;
  readonly label: string;
}) {
  return unfolding.folded || unfolding.opened ? (
    <div {...partOf(part.paneHeadUnfold)}>
      <IconButton
        icon={unfolding.opened ? iconName.up : iconName.down}
        label={label}
        isExpanded={unfolding.opened}
        onPress={unfolding.toggle}
      />
    </div>
  ) : null;
}

/** Where the whole head ends below the top of the pane: it keeps its size inside the layers that fold it. */
function endOf(content: HTMLElement, pane: HTMLElement): number {
  return content.getBoundingClientRect().bottom - pane.getBoundingClientRect().top;
}

/**
 * How high the first line of the head is: its first part that the browser draws, also one that a deeper part put into a
 * slot (a slot is no box of its own).
 */
function firstLineOf(content: HTMLElement): number {
  for (const child of content.children) {
    if (!(child instanceof HTMLElement)) {
      continue;
    }
    const line = child.matches(SLOT) ? firstLineOf(child) : child.offsetHeight;
    if (line > 0) {
      return line;
    }
  }
  return 0;
}

/** A slot of the head, in which deeper parts put their lines. */
const SLOT = `[data-part='${part.paneHeadSlot}']`;

/** The two sizes of the head the theme folds it by, measured once for the theme and the code. */
const headSizes: readonly RunTimeSize[] = [
  { name: "pane-head-end", of: endOf },
  { name: "pane-head-line", of: firstLineOf },
];

/**
 * A pane whose head folds to its first line while its boxes scroll, and opens again at their top (UX §6.5). The head is
 * laid over the boxes, which keep the room of the whole head at their start: the browser measures the head whole,
 * and the theme folds it by the scroll of the boxes, so it never jumps and nothing under the pointer moves. A pane that
 * does not fold keeps the same parts in the same places, so nothing is drawn afresh when the layout changes.
 */
export function PaneWithHead({ head, look, children, unfold }: PaneWithHeadProps) {
  const pane = useRef<HTMLDivElement>(null);
  const whole = useRef<HTMLDivElement>(null);
  const [title, setTitle] = useState<HTMLElement | null>(null);
  const [search, setSearch] = useState<HTMLElement | null>(null);
  const [view, setView] = useState<HTMLElement | null>(null);
  const [end, setEnd] = useState(0);
  const top = useRef<HTMLDivElement>(null);
  const held = useKeyboardFocusIn(top);
  const onPaper = useOnPaper();
  const holder = useCallback(() => pane.current, []);
  const onSizes = useCallback((sizes: readonly number[]) => {
    setEnd(sizes[0] ?? 0);
  }, []);
  const remeasure = useSizesOn(whole, holder, headSizes, onSizes);
  const folds = look === paneLook.folds && !onPaper;
  useScrollUnderHead(top, pane, folds);
  const unfolding = useUnfolding(pane, top, whole, folds);
  const above = folds ? end : 0;
  const known = useMemo(
    () => ({ slots: { title, search, view }, above, remeasure }),
    [title, search, view, above, remeasure],
  );
  return (
    <PaneHeadContext value={known}>
      <div
        ref={pane}
        {...partOf(part.pane, {
          variants: [look],
          states: [(held || unfolding.opened) && "whole"],
        })}
      >
        <div ref={top} {...partOf(part.paneHead)}>
          <div {...partOf(part.paneHeadFold)}>
            <div ref={whole} {...partOf(part.paneHeadContent)}>
              <div ref={setTitle} {...partOf(part.paneHeadSlot)} />
              {head}
              <div ref={setSearch} {...partOf(part.paneHeadSlot)} />
              <div ref={setView} {...partOf(part.paneHeadSlot)} />
            </div>
          </div>
          {/* At the end of the head, where it stands: the keys reach it after the controls of the head. */}
          {folds ? <UnfoldButton unfolding={unfolding} label={unfold} /> : null}
        </div>
        {children}
      </div>
    </PaneHeadContext>
  );
}
