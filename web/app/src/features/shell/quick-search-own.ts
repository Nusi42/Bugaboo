import { actionsSource } from "./quick-search-actions.ts";
import { documentsSource } from "./quick-search-documents.ts";
import { pagesSource } from "./quick-search-pages.ts";
import { recentSource } from "./quick-search-recent.ts";
import { savedSearchesSource } from "./quick-search-saved.ts";
import type { QuickSearchSource } from "./quick-search-sources.ts";

/**
 * The sources the shell has of its own that stand before the ones features add (the projects and the issues): the
 * empty window offers what was opened last first (*Recent*), and the pages of the app, the saved searches and the
 * actions follow. They answer at once, so they stand above every group that waits for the server: a group that lands
 * later never pushes them down (UX §6.2, `cfg_08`: nothing moves under the person's row).
 */
export const sourcesBefore: readonly QuickSearchSource[] = [
  recentSource,
  pagesSource,
  savedSearchesSource,
  actionsSource,
];

/** The sources of the shell after the ones features add: the documents stand after the issues, a group of their own. */
export const sourcesAfter: readonly QuickSearchSource[] = [documentsSource];
