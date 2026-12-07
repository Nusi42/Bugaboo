import { t } from "@bugaboo/messages";
import { iconName } from "@bugaboo/ui";

import { api } from "../../shared/api.ts";
import { documentAddress } from "../../shared/document-address.ts";
import { issueAddress } from "../../shared/paths.ts";
import type { QuickResult, QuickSearchSource } from "./quick-search-sources.ts";

/** How many of the last things opened the empty window offers. */
const OFFERED = 5;

/**
 * *Recent* as a source of quick search (UX §6.2): the issues and documents the person opened last, which the empty
 * window offers before the saved searches. The server answers only with what the person still sees; it keeps the list
 * for them, so it is the same on every device.
 */
export const recentSource: QuickSearchSource = {
  id: "recent",
  heading: t("search.recent-heading"),
  paused: true,
  offeredEmpty: true,
  search: async (query): Promise<readonly QuickResult[]> => {
    if (query.trim() !== "") {
      return [];
    }
    const { data } = await api.client.GET("/api/v1/me/recently-opened");
    return (data?.items ?? []).slice(0, OFFERED).map((item): QuickResult =>
      item.kind === "issue"
        ? {
            id: `issue/${item.id}`,
            title: item.name,
            path: issueAddress(item.id),
            icon: iconName.issues,
            place: item.id,
          }
        : {
            id: `document/${item.short_name}/${item.id}`,
            title: item.name,
            path: documentAddress(item.short_name, item.id, item.name),
            icon: item.document === "file" ? iconName.file : iconName.page,
            place: item.short_name,
          },
    );
  },
};
