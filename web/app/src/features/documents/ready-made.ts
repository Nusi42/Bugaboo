import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { useQuery } from "@tanstack/react-query";

import { api } from "../../shared/api.ts";
import { documentKeys } from "../../shared/document-keys.ts";
import { messageOf } from "../../shared/errors.ts";
import { undoStore } from "../../shared/optimistic-undo.ts";
import { pageSize } from "../../shared/paged.ts";
import { queryClient } from "../../shared/query-client.ts";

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

/** Reads the ready-made pages again after a change. */
async function refreshReadyMade(): Promise<void> {
  await queryClient.invalidateQueries({ queryKey: documentKeys.readyMade() });
}

/** Makes a ready-made page with a name and, when it is given, a text; its ID. */
export async function createReadyMadePage(name: string, text?: string): Promise<string> {
  const made = dataOf(
    await api.client.POST("/api/v1/ready-made-pages", {
      body: { name, ...(text === undefined ? {} : { text }) },
    }),
  );
  await refreshReadyMade();
  return made.id;
}

/**
 * Deletes a ready-made page, with *Undo* (UX §4.8): taking it back makes it again with its name and text. No page made
 * from it changes, as each is a copy.
 */
export async function deleteReadyMadePage(page: {
  readonly id: string;
  readonly name: string;
  readonly text: string;
  readonly version: number;
}): Promise<void> {
  dataOf(
    await api.client.DELETE("/api/v1/ready-made-pages/{page}", {
      params: { path: { page: page.id }, query: { version: page.version } },
    }),
  );
  await refreshReadyMade();
  undoStore.offer({
    message: t("documents.ready-made.deleted", { name: page.name }),
    undo: () => {
      createReadyMadePage(page.name, page.text).catch((error: unknown) => {
        undoStore.offer({ message: messageOf(error) });
      });
    },
  });
}

/** One ready-made page with its text, for its editor. */
export function useReadyMadePage(id: string) {
  return useQuery({
    queryKey: documentKeys.readyMadePage(id),
    queryFn: async () =>
      dataOf(
        await api.client.GET("/api/v1/ready-made-pages/{page}", {
          params: { path: { page: id } },
        }),
      ),
  });
}

/** Saves the text of a ready-made page under its edit lock. */
export async function saveReadyMadeText(
  id: string,
  input: { readonly text: string; readonly version: number; readonly lockToken: string },
): Promise<void> {
  dataOf(
    await api.client.PUT("/api/v1/ready-made-pages/{page}/text", {
      params: { path: { page: id } },
      body: { text: input.text, version: input.version, lock_token: input.lockToken },
    }),
  );
  await refreshReadyMade();
}
