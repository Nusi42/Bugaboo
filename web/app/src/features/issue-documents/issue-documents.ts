import type { Schema } from "@bugaboo/api-client";

import { api } from "../../shared/api.ts";
import { documentKeys } from "../../shared/document-keys.ts";
import { itemsOf, usePaged } from "../../shared/paged.ts";

/** The documents an issue is linked to, a page at a time, only those the reader may open. */
export function useIssueDocuments(readableId: string) {
  const list = usePaged({
    queryKey: documentKeys.ofIssue(readableId),
    read: (after) =>
      api.client.GET("/api/v1/issues/{issue}/documents", {
        params: { path: { issue: readableId }, query: after },
      }),
  });
  const documents: readonly Schema<"IssueDocumentItem">[] = itemsOf(list.data?.pages);
  return { list, documents };
}
