import { usePaged, pageSize } from "../../shared/paged.ts";
import { api } from "../../shared/api.ts";
import { documentKeys } from "../../shared/document-keys.ts";
import { type TrashedItem } from "./reads.ts";
import { refreshDocuments } from "../../shared/document-keys.ts";

/** The folders and documents in the trash of a project, newest first, a page at a time. */
export function useTrash(project: string) {
  return usePaged({
    queryKey: documentKeys.trash(project),
    read: (after) =>
      api.client.GET("/api/v1/projects/{project}/documents/trash", {
        params: { path: { project }, query: { limit: pageSize.short, ...after } },
      }),
  });
}

/** *Restore*: brings a folder back with what was deleted with it, or a document. The server judges where it goes. */
export function useRestoreFromTrash() {
  return api.query.useMutation("post", "/api/v1/projects/{project}/documents/{document}/restore", {
    onSettled: () => {
      void refreshDocuments();
    },
  });
}

/** An entry of the trash that has what a row needs: an address and a name. */
export type ShownTrashed = TrashedItem & { readonly id: string; readonly name: string };

/** The entry of the trash that a row is about: it has an address and a name, or it is not a row. */
export function trashed(item: Readonly<TrashedItem>): ShownTrashed | undefined {
  return item.id === undefined || item.id === null || item.name === undefined || item.name === null
    ? undefined
    : { ...item, id: item.id, name: item.name };
}
