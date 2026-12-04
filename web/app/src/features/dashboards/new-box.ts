import { gridColumns } from "@bugaboo/api-client";
import { breakpoints, part } from "@bugaboo/ui/tokens";

import type { BoxSize } from "./grid-layout.ts";

/** How many columns a new box starts with on a grid at least `bp-dashboard-wide` wide: a third of them (UX §4.10). */
export const NEW_BOX_COLUMNS_WIDE = gridColumns / 3;

/** A new box as a grid of this width (pixels) starts it: a third of the columns on a wide grid, else as asked. */
export function newBoxOn<T extends BoxSize>(box: T, gridWidth: number): T {
  return gridWidth >= breakpoints.dashboardWide ? { ...box, width: NEW_BOX_COLUMNS_WIDE } : box;
}

/** How wide the grid of the dashboard on the page is now, in pixels; 0 while it is not drawn. */
export function gridWidthNow(): number {
  return document.querySelector(`[data-part~="${part.dashboardGrid}"]`)?.clientWidth ?? 0;
}
