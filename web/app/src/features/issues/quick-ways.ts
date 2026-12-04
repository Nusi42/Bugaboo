import { t } from "@bugaboo/messages";
import { iconName } from "@bugaboo/ui/icons";
import type { SearchLanguage } from "@bugaboo/wasm-search";

import { searchHref } from "../../shared/search-address.ts";
import { nowhere } from "../../shared/search-tree.ts";
import { wordsFilter } from "../../shared/title-search.ts";
import { wayOf } from "../../shared/quick-way.ts";
import type { QuickResult } from "../shell/index.ts";
import { openNewIssue } from "./new-issue-state.ts";

/**
 * The ways on for the words typed (UX §6.2): *Search all issues for "…"*, which opens the Search page
 * with the words in its words box and ends the group of issues always, and *Create issue "…"*,
 * offered when nothing at all was found.
 */
export function waysOn(module: SearchLanguage, words: string): readonly QuickResult[] {
  const typed = words.trim();
  const filter = wordsFilter(typed);
  if (filter === null) {
    return [];
  }
  const text = module.print({ filter, sort: [], span: nowhere });
  return [
    {
      id: "search-all",
      title: t("search.all-issues-for", { words: typed }),
      icon: iconName.search,
      path: searchHref({ text }),
      way: wayOf.on,
    },
    {
      id: "create-issue",
      title: t("search.create-issue-named", { title: typed }),
      icon: iconName.plus,
      run: () => {
        openNewIssue(undefined, typed);
      },
      way: wayOf.instead,
    },
  ];
}
