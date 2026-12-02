import type { Schema } from "@bugaboo/api-client";
import type { LayoutMode } from "@bugaboo/ui";

/**
 * The boxes *Home* starts with at its first visit (ADR-0050, decision 6): a computer shows the timer
 * in its sidebar, so it starts without *My timer*; a phone and a tablet have no sidebar and start
 * with it.
 */
export function homeStartOf(layout: LayoutMode): Schema<"HomeStart"> {
  return layout === "computer" ? "without-timer" : "with-timer";
}
