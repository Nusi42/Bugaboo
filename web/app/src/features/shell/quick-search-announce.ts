import { t } from "@bugaboo/messages";

import { countOf, nothingFound } from "./quick-search-collect.ts";
import type { QuickFound } from "./use-quick-results.ts";

/**
 * The sentences a screen reader says when the results change: how many there are, or that nothing
 * was found, and that some results could not be loaded. Each is a catalog sentence of its own, said
 * one after the other. None while the server has yet to answer.
 */
export function announcement(found: QuickFound): readonly string[] {
  if (found.waiting) {
    return [];
  }
  const count = found.groups.reduce((sum, group) => sum + countOf(group), 0);
  const said = count === 0 ? t("search.nothing") : t("search.count", { count });
  return found.failed ? [said, t("search.partial")] : [said];
}

/**
 * The quiet line over the results that teaches (UX §6.2): before anything is typed, what Quick
 * search finds; when nothing was found, where it looked. None while the server has yet to answer
 * and when something was found.
 */
export function noteOf(found: QuickFound, query: string): string | undefined {
  if (query.trim() === "") {
    return t("search.hint");
  }
  return !found.waiting && nothingFound(found.groups) ? t("search.nothing") : undefined;
}
