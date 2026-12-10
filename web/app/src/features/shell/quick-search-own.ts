import { actionsSource } from "./quick-search-actions.ts";
import { documentsSource } from "./quick-search-documents.ts";
import { pagesSource } from "./quick-search-pages.ts";
import { recentSource } from "./quick-search-recent.ts";
import { savedSearchesSource } from "./quick-search-saved.ts";
import type { QuickSearchSource } from "./quick-search-sources.ts";

/**
 * The sources the shell has of its own that stand before the ones features add (the projects and the issues): the
 * empty window offers what was opened last first (*Recent*, UX §6.2).
 */
export const sourcesBefore: readonly QuickSearchSource[] = [recentSource];

/**
 * The sources of the shell after the ones features add: the documents stand after the issues and before the
 * settings and the other screens, then the saved searches and the actions (UX §6.2).
 */
export const sourcesAfter: readonly QuickSearchSource[] = [
  documentsSource,
  pagesSource,
  savedSearchesSource,
  actionsSource,
];
