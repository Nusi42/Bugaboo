import { useLayoutEffect, useSyncExternalStore } from "react";

import { createStore } from "../../shared/store.ts";
import { isOpenPage } from "../../shared/places.ts";
import { inDocuments, pinAddress, type Pin } from "./pins.ts";

/** The addresses of the pins into the documents that the sidebar draws now: a pin folded away is not among them. */
const drawn = createStore<readonly string[]>([]);

/** The pins to draw: all, or as many as the room holds. The sidebar tells where they lead; a sidebar that is gone draws none. */
export function useDrawnPins(
  pins: readonly Pin[],
  {
    all,
    room,
    reporting,
  }: { readonly all: boolean; readonly room: number; readonly reporting: boolean },
): readonly Pin[] {
  const shown = all ? pins : pins.slice(0, room);
  const where = reporting
    ? shown
        .filter((pin) => inDocuments(pin.kind))
        .map((pin) => pinAddress(pin))
        .join("\n")
    : "";
  // Before paint, so the pin that is drawn and the page of the project that is marked change in one frame.
  useLayoutEffect(() => {
    drawn.replace(where === "" ? [] : where.split("\n"));
    return () => {
      drawn.replace([]);
    };
  }, [where]);
  return shown;
}

/**
 * Whether a pin into the documents that the sidebar draws is the page that is open: then the pin is the marked item, not
 * the project's page. A pin folded away by the room left leaves the project's page marked, so one item always is.
 */
export function usePinIsOpen(pathname: string): boolean {
  return useSyncExternalStore(drawn.subscribe, drawn.snapshot).some((address) =>
    isOpenPage(address, pathname),
  );
}
