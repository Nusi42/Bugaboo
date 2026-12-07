import { readStoredJson, storageKey, writeStored } from "@bugaboo/ui";
import { useSyncExternalStore } from "react";

import { signedInPersonId } from "../../shared/session.ts";
import { createStore } from "../../shared/store.ts";

/**
 * The parts of the side of a page (UX §4.8): *On this page*, *Related issues*, *Details* and *Versions*, in the order
 * they are drawn. Each can be hidden by the person; the choice is kept in this browser, for each person.
 */
export const sideParts = {
  contents: "contents",
  related: "related",
  details: "details",
  versions: "versions",
} as const;

/** One part of the side. */
export type SidePart = (typeof sideParts)[keyof typeof sideParts];

/** The parts in the order they are drawn. */
export const sidePartOrder: readonly SidePart[] = Object.values(sideParts);

/** What is kept: the hidden parts of each person who used this browser, by the person's ID. */
type Kept = Readonly<Record<string, readonly SidePart[]>>;

function isPart(value: unknown): value is SidePart {
  return sidePartOrder.some((known) => known === value);
}

/** What was kept, as far as it can be read: anything else is read as nothing hidden. */
function readKept(): Kept {
  const kept = readStoredJson(storageKey.documentSide);
  if (typeof kept !== "object" || kept === null) {
    return {};
  }
  return Object.fromEntries(
    Object.entries(kept).map(([person, parts]: readonly [string, unknown]) => [
      person,
      Array.isArray(parts) ? parts.filter((one) => isPart(one)) : [],
    ]),
  );
}

const hidden = createStore<Kept>(readKept());

/** No part hidden: the side of a person who has not chosen. */
const noneHidden: readonly SidePart[] = [];

/** The parts the signed-in person hid, and the way to hide or show one. */
export function useHiddenParts(): {
  readonly hidden: readonly SidePart[];
  readonly turn: (part: SidePart) => void;
} {
  const kept = useSyncExternalStore(hidden.subscribe, hidden.snapshot);
  const person = signedInPersonId() ?? "";
  const mine = kept[person] ?? noneHidden;
  return {
    hidden: mine,
    turn: (part) => {
      const next = mine.includes(part) ? mine.filter((one) => one !== part) : [...mine, part];
      const all = { ...hidden.snapshot(), [person]: next };
      hidden.replace(all);
      writeStored(storageKey.documentSide, JSON.stringify(all));
    },
  };
}
