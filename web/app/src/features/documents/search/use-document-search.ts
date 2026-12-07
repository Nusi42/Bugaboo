import type { ReadonlyDeep, Schema } from "@bugaboo/api-client";
import { keepPreviousData } from "@tanstack/react-query";

import { api } from "../../../shared/api.ts";
import { documentKeys } from "../../../shared/document-keys.ts";
import { fieldList, itemsOf, usePaged } from "../../../shared/paged.ts";
import { useSettled } from "../../../shared/use-later.ts";

/** One folder or document that holds the words. */
export type Hit = ReadonlyDeep<Schema<"DocumentHitItem">>;

/** The hits as the screen reads them: nothing of them is changed. */
function readOnly(hits: readonly Schema<"DocumentHitItem">[]): readonly Hit[] {
  return hits;
}

/** The fields of a hit that the screen shows (PERF-02). */
const shown = fieldList<Hit>(["id", "name", "kind", "found_in", "piece", "path", "project"]);

/**
 * The hits for the words typed, in one project or in every project the person sees (DOC-05, ADR-0016), a page at a time
 * with *Show more* and no total. It asks once the person has paused typing, so a fast typist costs one request; the
 * server finds only what the reader sees (the one rule of sight of documents), so nothing here decides who sees what.
 */
export function useDocumentSearch(words: string, project: string | null) {
  const settled = useSettled(words.trim());
  const list = usePaged(
    {
      queryKey: documentKeys.search(project, settled),
      read: (after) =>
        api.client.GET("/api/v1/search/documents", {
          params: {
            query: {
              q: settled,
              fields: shown,
              ...(project === null ? {} : { project }),
              ...after,
            },
          },
        }),
    },
    { enabled: settled !== "", placeholderData: keepPreviousData },
  );
  return {
    list,
    hits: readOnly(itemsOf(list.data?.pages)),
    /** The words the hits are for, once they have paused. */
    settled,
    /** The person typed again and the hits shown are for older words. */
    waiting: settled !== words.trim(),
  };
}
