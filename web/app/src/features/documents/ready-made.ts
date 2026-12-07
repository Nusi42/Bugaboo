import { dataOf } from "@bugaboo/api-client";
import { useQuery } from "@tanstack/react-query";

import { api } from "../../shared/api.ts";
import { documentKeys } from "../../shared/document-keys.ts";
import { pageSize } from "../../shared/paged.ts";

/**
 * The ready-made pages of the organization, in their order (DOC-06): what *New page* offers, and what *Organization
 * settings › Ready-made pages* lists. The list is short; one page of the largest size holds it.
 */
export function useReadyMadePages() {
  return useQuery({
    queryKey: documentKeys.readyMade(),
    queryFn: async () =>
      dataOf(
        await api.client.GET("/api/v1/ready-made-pages", {
          params: { query: { limit: pageSize.largest } },
        }),
      ).items,
  });
}
