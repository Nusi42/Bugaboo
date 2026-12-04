import { t } from "@bugaboo/messages";
import {
  buttonLook,
  buttonShape,
  buttonType,
  Icon,
  iconName,
  iconSize,
  Link,
  part,
  partOf,
  usePlace,
} from "@bugaboo/ui";
import {
  useEffect,
  useEffectEvent,
  useRef,
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
} from "react";

import { savedSearchAddress } from "../../shared/paths.ts";
import { searchHref } from "../../shared/search-address.ts";
import { readsSearch } from "./box-draft.ts";
import type { Box } from "./dashboards.ts";
import { gridPlaceOf } from "./grid-layout.ts";
import { useHeldSpan } from "./use-held-span.ts";
import type { DragHandlers } from "./use-grid-drag.ts";

/** For how many frames the handle takes the focus back from a menu that closes. */
const focusTries = 20;

/** How a box can be placed now: by a pointer and by its keys on a computer in *Change*, or not at all. */
export interface BoxPlacing {
  /** The title and the corner drag the box (a computer in *Change*). */
  readonly drag?: { readonly move: DragHandlers; readonly resize: DragHandlers } | undefined;
  /** The box is the one being dragged: it stays, quiet, and its shadow shows where it lands. */
  readonly dragging: boolean;
  /** *Move …* or *Resize …* works on this box with the keys. */
  readonly keys: boolean;
  /** The keys of the handle while it works. */
  readonly onKeyDown: (event: KeyboardEvent<HTMLElement>) => void;
  /** The focus left something in the box: whether it went to something else in the box (`focusout`). */
  readonly onBlur: (stillInBox: boolean) => void;
  /** The handle was pressed with the keyboard: *Move …* starts. */
  readonly onPress: () => void;
}

/**
 * Gives the focus to the element while `on`: the menu that chose *Move …* gives the focus back to its button when it has
 * closed, some frames later, and the handle takes it once that has happened, so the person hears where the box is.
 */
function useFocusWhile(element: Readonly<RefObject<HTMLElement | null>>, on: boolean): void {
  useEffect(() => {
    if (!on) {
      return () => {};
    }
    let tries = focusTries;
    let frame = 0;
    const take = (): void => {
      const target = element.current;
      if (target !== null && document.activeElement !== target) {
        target.focus();
      }
      tries -= 1;
      if (tries > 0) {
        frame = requestAnimationFrame(take);
      }
    };
    frame = requestAnimationFrame(take);
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [element, on]);
}

/**
 * Tells `onBlur` each time the focus leaves something in the element (`focusout`) whether it stays in it: Tab past the
 * menu of a box or a click elsewhere ends *Move …* or *Resize …*, while the menu that chose it gives the focus back to its
 * own button in the box, which is not leaving it.
 */
function useFocusLeaving(
  element: Readonly<RefObject<HTMLElement | null>>,
  onBlur: (stillInBox: boolean) => void,
): void {
  const told = useEffectEvent((stillInBox: boolean) => {
    onBlur(stillInBox);
  });
  useEffect(() => {
    const frame = element.current;
    if (frame === null) {
      return () => {};
    }
    const listen = (event: { readonly relatedTarget: unknown }): void => {
      const next = event.relatedTarget;
      told(next instanceof Node && frame.contains(next));
    };
    frame.addEventListener("focusout", listen);
    return () => {
      frame.removeEventListener("focusout", listen);
    };
  }, [element]);
}

/** The head of a box: its title (in *Change* the handle a pointer drags, with the button that takes the keys), its menu. */
function BoxHead({
  box,
  placing,
  menu,
}: {
  readonly box: Box;
  readonly placing: BoxPlacing;
  readonly menu: ReactNode;
}) {
  const keys = useRef<HTMLButtonElement>(null);
  useFocusWhile(keys, placing.keys);
  const { drag } = placing;
  const title = <h2 {...partOf(part.dashboardBoxTitle)}>{box.title}</h2>;
  return (
    <div {...partOf(part.dashboardBoxHead)}>
      {drag === undefined ? (
        title
      ) : (
        <div {...partOf(part.dashboardBoxHandle)} {...drag.move}>
          <button
            ref={keys}
            type={buttonType.button}
            {...partOf(part.button, { variants: [buttonLook.quiet, buttonShape.square] })}
            aria-label={t("dashboards.place", { title: box.title })}
            onKeyDown={placing.onKeyDown}
            onClick={placing.onPress}
          >
            <Icon name={iconName.grip} size={iconSize.small} />
          </button>
          {title}
        </div>
      )}
      {menu}
    </div>
  );
}

/** Where *Show all* leads: the search a box reads, when it reads one. */
function allOf(box: Box): string | undefined {
  if (!readsSearch(box.kind, box.span ?? "search")) {
    return undefined;
  }
  return box.saved_search === null || box.saved_search === undefined
    ? searchHref({ text: box.search_text ?? "" })
    : savedSearchAddress(box.saved_search);
}

/** What makes a box another content: its kind, its field, its shape, its time and its search. */
function showsOf(box: Box): string {
  return JSON.stringify([box.kind, box.by, box.shape, box.span, box.saved_search, box.search_text]);
}

/**
 * What a box shows, as high as the first read made it (UX §6.5, §6.4): the box grows with its first read and the main
 * column scrolls the page, so a box never has a scroll box of its own. A later read that holds more is cut off at the
 * held height, and *Show all* at the foot opens the search the box reads, so the boxes under it never move.
 */
function BoxBody({
  box,
  ready,
  children,
}: {
  readonly box: Box;
  readonly ready: boolean;
  readonly children: ReactNode;
}) {
  const content = useRef<HTMLDivElement>(null);
  const inner = useRef<HTMLDivElement>(null);
  const { held, overflowing } = useHeldSpan({ inner, ready, shows: showsOf(box) });
  usePlace(content, { "box-held": held ?? 0 });
  const all = allOf(box);
  return (
    <div {...partOf(part.dashboardBoxBody)}>
      <div
        ref={content}
        {...partOf(part.dashboardBoxContent, {
          states: [held !== null && all !== undefined && "held"],
        })}
      >
        <div ref={inner} {...partOf(part.dashboardBoxInner)}>
          {children}
        </div>
        {overflowing && all !== undefined ? (
          <span {...partOf(part.dashboardBoxAll)}>
            <Link href={all} label={t("dashboards.show-all-of", { title: box.title })}>
              {t("dashboards.show-all")}
            </Link>
          </span>
        ) : null}
      </div>
    </div>
  );
}

export interface BoxFrameProps {
  readonly box: Box;
  readonly placing: BoxPlacing;
  /** The menu of the box in *Change*. */
  readonly menu: ReactNode;
  /** The read of the box is in, so its height can be held. */
  readonly ready: boolean;
  readonly children: ReactNode;
}

/**
 * One box on the grid (UX §4.10): its title (in *Change* the handle a pointer drags, with the button that takes the
 * keys of *Move …* and *Resize …*) and its menu, what it shows, and in *Change* its corner. It stands on its place in
 * the grid by the numbers of the grid of the theme (`box-column` …).
 */
export function BoxFrame({ box, placing, menu, ready, children }: BoxFrameProps) {
  const ref = useRef<HTMLLIElement>(null);
  usePlace(ref, gridPlaceOf(box));
  useFocusLeaving(ref, placing.onBlur);
  const { drag } = placing;
  return (
    <li
      ref={ref}
      {...partOf(part.dashboardBox, {
        states: [placing.dragging && "dragging", placing.keys && "keys"],
      })}
    >
      <BoxHead box={box} placing={placing} menu={menu} />
      <BoxBody box={box} ready={ready}>
        {children}
      </BoxBody>
      {drag === undefined ? null : (
        // The corner is for the pointer; the keyboard has *Resize …* in the menu.
        <span {...partOf(part.dashboardBoxCorner)} {...drag.resize} aria-hidden>
          <Icon name={iconName.resize} size={iconSize.small} />
        </span>
      )}
    </li>
  );
}
