import type { ReadonlyDeep, Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { iconName, type IconName } from "@bugaboo/ui";

import { api } from "../../shared/api.ts";
import { documentAddress } from "../../shared/document-address.ts";
import { fieldList } from "../../shared/paged.ts";
import type { QuickResult, QuickSearchSource } from "./quick-search-sources.ts";

/** How many documents quick search shows for words. */
const RESULTS = 8;

type Hit = ReadonlyDeep<Schema<"DocumentHitItem">>;

/** The icon of a hit: a folder, a page or a file. */
const iconOf: Readonly<Record<string, IconName>> = {
  folder: iconName.folder,
  page: iconName.page,
  file: iconName.file,
};

/** A hit as a result: its name, with the folders it is in and its project quiet at the end. */
function resultOf(hit: Hit): readonly QuickResult[] {
  const { id, name, project, kind } = hit;
  const short = project?.short_name;
  if (typeof id !== "string" || typeof name !== "string" || typeof short !== "string") {
    return [];
  }
  const folders = (hit.path ?? []).map((step) => step.name);
  return [
    {
      id: `${short}/${id}`,
      title: name,
      path: documentAddress(short, id, name),
      icon: iconOf[kind ?? "page"] ?? iconName.page,
      place: [short, ...folders].join(" / "),
    },
  ];
}

/**
 * Documents as a source of quick search (DOC-05, UX §6.2): folders, pages and files whose name holds every word typed,
 * in their own group after the issues. The server answers only with what the person sees (the one rule of sight of
 * documents), so nothing here decides who sees what; it asks for the names only, which is quick search's use of it.
 */
export const documentsSource: QuickSearchSource = {
  id: "documents",
  heading: t("search.documents-heading"),
  paused: true,
  search: async (query): Promise<readonly QuickResult[]> => {
    if (query.trim() === "") {
      return [];
    }
    const { data } = await api.client.GET("/api/v1/search/documents", {
      params: {
        query: {
          q: query,
          names: true,
          limit: RESULTS,
          fields: fieldList<Hit>(["id", "name", "kind", "project", "path"]),
        },
      },
    });
    return (data?.items ?? []).flatMap((hit: Hit) => resultOf(hit));
  },
};
