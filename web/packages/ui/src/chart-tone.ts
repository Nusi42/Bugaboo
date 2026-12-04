import { groupTint, priorityEdge } from "./row-state.ts";
import type { PriorityWord, StatusGroup } from "./status.ts";
import type { PartChoices } from "./parts.ts";

/** The color of a bar: that of a status group or a priority, as a row of a list tints or edges it. */
export type ChartTone = NonNullable<PartChoices<"chart-bar.fill">["states"]>[number] & string;

/** What tells the color of a bar: the status group or the priority its group is. */
export interface ToneSource {
  readonly statusGroup?: StatusGroup | undefined;
  readonly priority?: PriorityWord | undefined;
}

/**
 * The color of the bar of a group: that of its status group or its priority (only High and Critical have one), none for
 * any other group, which keeps the one color of the chart.
 */
export function toneOfGroup(group: ToneSource): ChartTone | undefined {
  if (group.statusGroup !== undefined) {
    return groupTint(group.statusGroup);
  }
  return group.priority === undefined ? undefined : priorityEdge(group.priority);
}
