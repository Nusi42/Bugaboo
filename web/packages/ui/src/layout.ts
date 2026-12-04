import { useSyncExternalStore } from "react";

import { breakpoints } from "./tokens.ts";

/** The three sizes of screen the layout is made for (UX §3). */
export const layoutModes = ["phone", "tablet", "computer"] as const;
export type LayoutMode = (typeof layoutModes)[number];

/** The widest the window can be, as the layout sees it: a phone is narrower than a tablet. */
const queries = {
  computer: `(min-width: ${String(breakpoints.computer)}px)`,
  tablet: `(min-width: ${String(breakpoints.tablet)}px)`,
} as const;

/** The layout for a window of this width in pixels. */
export function layoutForWidth(width: number): LayoutMode {
  if (width >= breakpoints.computer) {
    return "computer";
  }
  return width >= breakpoints.tablet ? "tablet" : "phone";
}

function readLayout(): LayoutMode {
  if (matchMedia(queries.computer).matches) {
    return "computer";
  }
  return matchMedia(queries.tablet).matches ? "tablet" : "phone";
}

function subscribe(listener: () => void): () => void {
  const watched = [matchMedia(queries.computer), matchMedia(queries.tablet)];
  for (const query of watched) {
    query.addEventListener("change", listener);
  }
  return () => {
    for (const query of watched) {
      query.removeEventListener("change", listener);
    }
  };
}

const roomForDock = `(min-width: ${String(breakpoints.assistantDock)}px)`;

function readRoomForDock(): boolean {
  return matchMedia(roomForDock).matches;
}

function subscribeRoomForDock(listener: () => void): () => void {
  const watched = matchMedia(roomForDock);
  watched.addEventListener("change", listener);
  return () => {
    watched.removeEventListener("change", listener);
  };
}

/**
 * Whether the window is wide enough for the assistant to stand beside the page: the page keeps the room it has
 * at the computer layout. Narrower, the assistant opens as a layer from the end (the breakpoint is a token).
 */
export function useRoomForDock(): boolean {
  return useSyncExternalStore(subscribeRoomForDock, readRoomForDock);
}

const upright = "(orientation: portrait)";

function readUpright(): boolean {
  return matchMedia(upright).matches;
}

function subscribeUpright(listener: () => void): () => void {
  const watched = matchMedia(upright);
  watched.addEventListener("change", listener);
  return () => {
    watched.removeEventListener("change", listener);
  };
}

/** Whether the window is held upright (taller than wide); it follows the window when it is turned. */
export function useUpright(): boolean {
  return useSyncExternalStore(subscribeUpright, readUpright);
}

/** The layout where there is no window to measure (a page drawn as text on the server, a test): a computer. */
function serverLayout(): LayoutMode {
  return "computer";
}

/** The layout of the window right now; it follows the window when it is resized or turned. */
export function useLayout(): LayoutMode {
  return useSyncExternalStore(subscribe, readLayout, serverLayout);
}

/** Whether the window is lower than `least` pixels, read and followed as the window is resized. */
function lowerThan(least: number) {
  const query = `(min-height: ${String(least)}px)`;
  return {
    read: (): boolean => !matchMedia(query).matches,
    subscribe: (listener: () => void): (() => void) => {
      const watched = matchMedia(query);
      watched.addEventListener("change", listener);
      return () => {
        watched.removeEventListener("change", listener);
      };
    },
  };
}

/** Lower than `bp-sidebar-tall`, the lowest window that keeps the group at the bottom of the sidebar open. */
const short = lowerThan(breakpoints.sidebarTall);
/** Lower than `bp-window-low`: a computer shows the legend behind a button and the lines over a list as one (UX §6.5). */
const low = lowerThan(breakpoints.windowLow);

/** Whether the window is too low for the whole sidebar (M5-F150); it follows the window as it is resized. */
export function useShortWindow(): boolean {
  return useSyncExternalStore(short.subscribe, short.read);
}

/** Whether the window is a low one (`bp-window-low`), where the room over a list goes to its rows (UX §6.5). */
export function useLowWindow(): boolean {
  return useSyncExternalStore(low.subscribe, low.read);
}
