import type { ReadonlyDeep, Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { containsEveryWord } from "@bugaboo/ui";

import { api } from "../../shared/api.ts";
import { fieldList, pageSize } from "../../shared/paged.ts";
import { savedSearchAddress } from "../../shared/paths.ts";
import { personName } from "../../shared/person.ts";
import { shownAsIcon } from "../../shared/shown-as.ts";
import type { QuickResult, QuickSearchSource } from "./quick-search-sources.ts";

/** How many saved searches quick search shows for words. */
const RESULTS = 8;

/** How many of the person's own saved searches the empty window offers. */
const OFFERED = 3;

type Item = ReadonlyDeep<Schema<"SavedSearchItem">>;

/** The result of a saved search: the icon of how it shows its results, and who made it. */
function resultOf(item: Item): QuickResult {
  return {
    id: item.id,
    title: item.name,
    path: savedSearchAddress(item.id),
    icon: shownAsIcon(item.presentation.view),
    place: t("common.made-by", { person: personName(item.maker) }),
  };
}

/** The saved searches of one set (the ones the person made, or the ones shared with them) that the words name. */
async function namedLike(
  query: string,
  scope: Schema<"SearchSet">,
  limit: number = pageSize.largest,
): Promise<readonly QuickResult[]> {
  const { data } = await api.client.GET("/api/v1/saved-searches", {
    params: {
      query: {
        scope,
        fields: fieldList<Item>(["id", "name", "presentation", "maker"]),
        limit,
      },
    },
  });
  return (data?.items ?? [])
    .filter((item: Item) => containsEveryWord(item.name, query))
    .map((item: Item) => resultOf(item));
}

/**
 * Saved searches as a source of quick search (CFG-08): the ones the person made and the ones shared
 * with them whose name holds every word typed. The server answers only with the ones the person
 * may open, so nothing here decides who sees what.
 */
export const savedSearchesSource: QuickSearchSource = {
  id: "saved-searches",
  heading: t("search.saved-heading"),
  paused: true,
  offeredEmpty: true,
  search: async (query): Promise<readonly QuickResult[]> => {
    if (query.trim() === "") {
      return namedLike("", "mine", OFFERED);
    }
    const [mine, shared] = await Promise.all([
      namedLike(query, "mine"),
      namedLike(query, "shared"),
    ]);
    return [...mine, ...shared].slice(0, RESULTS);
  },
};
