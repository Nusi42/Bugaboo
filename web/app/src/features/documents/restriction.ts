import { api } from "../../shared/api.ts";
import { refreshDocuments } from "../../shared/document-keys.ts";
import type { DocumentShown } from "./documents.ts";

/** What *Restricted* sets: the IDs of the groups, and whether a folder is also kept from AI. */
export interface Restriction {
  readonly groups: readonly string[];
  readonly keptFromAi: boolean;
}

/** The restriction a folder or document has of its own now, as the reader who may restrict it is told it. */
export function restrictionOf(entry: Pick<DocumentShown, "restriction">): Restriction {
  const own = entry.restriction.own;
  return {
    groups: own?.groups?.map((group) => group.id) ?? [],
    keptFromAi: own?.kept_from_ai ?? false,
  };
}

/** *Save* in *Restricted*: no group at all takes the restriction away. The server judges every choice. */
export function useRestrict(project: string, entry: DocumentShown) {
  const restrict = api.query.useMutation(
    "put",
    "/api/v1/projects/{project}/documents/{document}/restriction",
    {
      onSettled: () => {
        void refreshDocuments();
      },
    },
  );
  return {
    send: (setting: Restriction, done: () => void) => {
      restrict.mutate(
        {
          params: { path: { project, document: entry.id } },
          body: {
            version: entry.version,
            groups: [...setting.groups],
            kept_from_ai: entry.kind === "folder" && setting.keptFromAi,
          },
        },
        { onSuccess: done },
      );
    },
    busy: restrict.isPending,
    error: restrict.error,
  };
}
