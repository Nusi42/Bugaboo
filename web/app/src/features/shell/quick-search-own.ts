import { actionsSource } from "./quick-search-actions.ts";
import { documentsSource } from "./quick-search-documents.ts";
import { pagesSource } from "./quick-search-pages.ts";
import { recentSource } from "./quick-search-recent.ts";
import { savedSearchesSource } from "./quick-search-saved.ts";
import type { QuickSearchSource } from "./quick-search-sources.ts";

/**
 * The sources the shell has of its own, before the ones that features add: the empty window offers what was opened last
 * first (*Recent*), then the saved searches, then the actions (UX §6.2).
 */
export const sourcesBefore: readonly QuickSearchSource[] = [
  recentSource,
  pagesSource,
  savedSearchesSource,
  actionsSource,
];

/** The sources of the shell that come after the ones features add: the documents stand after the issues. */
export const sourcesAfter: readonly QuickSearchSource[] = [documentsSource];
