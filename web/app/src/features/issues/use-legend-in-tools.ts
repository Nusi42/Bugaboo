import { useLayout } from "@bugaboo/ui";
import { useLowWindow } from "@bugaboo/ui/layout";

/**
 * Whether the legend of the colors stands in the row of the view options (*Show as*, *Group by*, *Customize*): on a
 * computer whose window is not low and, in a list, with no issue open beside it. Everywhere else it is the *Legend*
 * button (UX §4.3, §6.5).
 */
export function useLegendInTools(beside: boolean): boolean {
  const layout = useLayout();
  const low = useLowWindow();
  return !beside && !low && layout === "computer";
}
