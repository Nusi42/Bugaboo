import type { Schema } from "@bugaboo/api-client";

import { api } from "../../../shared/api.ts";
import { documentKeys } from "../../../shared/document-keys.ts";
import { itemsOf, usePaged } from "../../../shared/paged.ts";
import type { DocumentShown } from "../documents.ts";

/** A link made by hand; the others come from the text of a page (*Mentioned in*). */
export const BY_HAND: Schema<"LinkKind"> = "by-hand";

/** The issues a page or file is linked to, a page at a time, as the reader may see them. */
export function useRelatedIssues(item: DocumentShown) {
  const project = item.project.short_name;
  const list = usePaged({
    queryKey: documentKeys.issues(project, item.id),
    read: (after) =>
      api.client.GET("/api/v1/projects/{project}/documents/{document}/issues", {
        params: { path: { project, document: item.id }, query: after },
      }),
  });
  const related: readonly Schema<"DocumentIssueItem">[] = itemsOf(list.data?.pages);
  return { list, related };
}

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
