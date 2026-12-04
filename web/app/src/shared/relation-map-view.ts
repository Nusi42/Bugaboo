/**
 * What the address of a relation map says besides its start (UX §2.1, §4.15): how many steps away
 * it walks and which kinds of relation it shows. Written once for the map of an issue, the map of a
 * search and their tools.
 */

import type { Schema } from "@bugaboo/api-client";

/**
 * How many steps away a relation map walks: 1, 2 or 3, or none for *Everything*, which is the most
 * the search language walks (M10-Q11); the server knows that number, the screen does not.
 */
export type StepsAway = 1 | 2 | 3 | undefined;

/** The steps a person can choose, nearest first; the last is *Everything*. */
export const stepChoices: readonly StepsAway[] = [1, 2, 3, undefined];

/**
 * Which relations a map walks and draws (*Kinds shown*): the kinds of relation turned off by their
 * IDs, and whether *part of* is on. Nothing turned off is every kind, also one made later.
 */
export interface KindsShown {
  readonly hidden: readonly string[];
  readonly partOf: boolean;
}

/** Every kind shown, *part of* too: how a map starts. */
export const everyKind: KindsShown = { hidden: [], partOf: true };

/** The names of the parts of the address of a map. */
export const mapParam = { steps: "steps", hide: "hide", partOf: "parts" } as const;

/** What separates the kinds turned off in the address. */
const listSeparator = ",";

/**
 * What the address writes for no kind turned off, where what it starts from turns some off (a saved
 * map): an empty part is no part of an address. A dash is no ID of a kind.
 */
const noneHidden = "-";

/** What the address writes for *part of* turned off, and turned on where it starts off. */
const partOfOff = "0";
const partOfOn = "1";

/**
 * The kinds shown that the parts `hide` and `parts` of an address say, over `usual` (what the map
 * starts from: every kind, or what a saved search keeps) for a part the address leaves out.
 */
export function kindsShownOf(
  hide: string | undefined,
  parts: string | undefined,
  usual: KindsShown,
): KindsShown {
  const hidden =
    hide === undefined
      ? usual.hidden
      : hide === "" || hide === noneHidden
        ? []
        : hide.split(listSeparator);
  return { hidden, partOf: parts === undefined ? usual.partOf : parts !== partOfOff };
}

/** The parts of an address that say the kinds shown: only what differs from `usual`. */
export function kindsShownParts(
  shown: KindsShown,
  usual: KindsShown,
): { hide?: string; parts?: string } {
  const written = shown.hidden.join(listSeparator);
  return {
    ...(written === usual.hidden.join(listSeparator)
      ? {}
      : { [mapParam.hide]: written === "" ? noneHidden : written }),
    ...(shown.partOf === usual.partOf
      ? {}
      : { [mapParam.partOf]: shown.partOf ? partOfOn : partOfOff }),
  };
}

/** The kinds shown as a saved search keeps them (QRY-06, M10-F203). */
export function mapOptionsOf(shown: KindsShown): Schema<"MapOptionsBody"> {
  return { hidden_kinds: [...shown.hidden], part_of: shown.partOf };
}

/** The kinds shown a saved search keeps. */
export function kindsShownFrom(options: Schema<"MapOptionsBody">): KindsShown {
  return { hidden: options.hidden_kinds, partOf: options.part_of };
}
