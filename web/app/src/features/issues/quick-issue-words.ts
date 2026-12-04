import type { SearchLanguage } from "@bugaboo/wasm-search";

import { api } from "../../shared/api.ts";
import { isInvalidSearch } from "../../shared/errors.ts";
import { fieldList } from "../../shared/paged.ts";
import { titleSearchText } from "../../shared/title-search.ts";
import type { QuickResult } from "../shell/index.ts";
import type { ListedIssue } from "./issues.ts";
import { resultOf, type FoundIssue } from "./quick-issue.tsx";

/** How many issues quick search shows for words (M5-Q3). */
export const ISSUE_RESULTS = 10;

/** The server refuses the text as a search (too many words, too long): it finds nothing. */
function isRefusedText(error: unknown): boolean {
  return isInvalidSearch(error);
}

/** The first issues whose title holds the words, among those the person may see. */
export async function issuesWithWords(
  module: SearchLanguage,
  words: string,
): Promise<readonly QuickResult[]> {
  const q = titleSearchText(module, words);
  if (q === undefined) {
    return [];
  }
  try {
    const { data } = await api.client.GET("/api/v1/search/issues", {
      params: {
        query: {
          q,
          fields: fieldList<ListedIssue>([
            "id",
            "readable_id",
            "title",
            "status",
            "priority",
            "issue_type",
            "project",
          ]),
          limit: ISSUE_RESULTS,
        },
      },
    });
    return (data?.items ?? []).flatMap((item: FoundIssue) => resultOf(item));
  } catch (error) {
    if (isRefusedText(error)) {
      return [];
    }
    throw error;
  }
}
