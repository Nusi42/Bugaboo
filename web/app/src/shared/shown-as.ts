import type { MessageKey } from "@bugaboo/messages";
import { iconName, type IconName } from "@bugaboo/ui/icons";

import type { ShownAs } from "./list-view.ts";

/** One way to show the results of a search (*Show as*, UX §2.1): its word, the key of its name and its icon. */
export interface ShownAsChoice {
  readonly value: ShownAs;
  readonly label: MessageKey;
  readonly icon: IconName;
}

/**
 * The ways to show results, in the order *Show as* offers them, each with its name and icon. The
 * icon also stands before a saved search in the sidebar and in Quick search, so it says how that
 * search shows its results (UX §4.3).
 */
export const shownAsChoices = [
  { value: "list", label: "timeline.show-as-list", icon: iconName.list },
  { value: "board", label: "board.show-as-board", icon: iconName.board },
  { value: "timeline", label: "timeline.show-as-timeline", icon: iconName.timeline },
  { value: "map", label: "timeline.show-as-map", icon: iconName.map },
  { value: "calendar", label: "calendar.show-as-calendar", icon: iconName.calendar },
] as const satisfies readonly ShownAsChoice[];

/** The icon of a way to show results. */
export function shownAsIcon(kind: ShownAs): IconName {
  return shownAsChoices.find((choice) => choice.value === kind)?.icon ?? iconName.list;
}
