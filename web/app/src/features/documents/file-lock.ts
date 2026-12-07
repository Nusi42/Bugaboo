import { dataOf } from "@bugaboo/api-client";
import { useMutation } from "@tanstack/react-query";

import { api } from "../../shared/api.ts";
import { refreshDocuments } from "../../shared/document-keys.ts";
import type { DocumentShown } from "./documents.ts";

/** The calls on the lock for editing of one file: the one place the panel of a file and the menu of a row both use. */
export function lockCalls(project: string, file: string) {
  const params = { path: { project, document: file } };
  const path = "/api/v1/projects/{project}/documents/{document}/lock";
  return {
    /** Takes the lock on the version of the file the person looked at. */
    take: async (version: number): Promise<void> => {
      dataOf(await api.client.POST(path, { params, body: { version } }));
      await refreshDocuments();
    },
    /** Ends the lock: the holder's own, or another's for a person with *Delete documents*. */
    end: async (): Promise<void> => {
      dataOf(await api.client.DELETE(path, { params }));
      await refreshDocuments();
    },
    /** Tells the holder that somebody waits for the file. */
    ask: async (): Promise<void> => {
      await api.client.POST(`${path}/ask-to-finish`, { params });
    },
  };
}

/**
 * The three things a person does with the lock for editing of a file in its panel: take it, end it (*Unlock*: the holder's
 * own, or another's with *Delete documents*), and ask its holder to finish. The server judges each; the file is read
 * again after each, so the badge is what the server says.
 */
export function useFileLock(project: string, file: DocumentShown) {
  const calls = lockCalls(project, file.id);
  const take = useMutation({ mutationFn: () => calls.take(file.version) });
  const end = useMutation({ mutationFn: calls.end });
  const ask = useMutation({ mutationFn: calls.ask });
  return {
    take: () => {
      take.mutate();
    },
    end: () => {
      end.mutate();
    },
    ask: () => {
      ask.mutate();
    },
    asked: ask.isSuccess,
    busy: take.isPending || end.isPending || ask.isPending,
    error: take.error ?? end.error ?? ask.error,
  };
}
