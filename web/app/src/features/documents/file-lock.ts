import { api } from "../../shared/api.ts";
import { refreshDocuments } from "../../shared/document-keys.ts";
import type { DocumentShown } from "./documents.ts";

/** The address of the lock of a file, for each of its three calls. */
const lockPath = "/api/v1/projects/{project}/documents/{document}/lock";

/**
 * The three things a person does with the lock for editing of a file: take it, end it (*Unlock*: the holder's own, or
 * another's with *Delete documents*), and ask its holder to finish. The server judges each; the file is read again
 * after each, so the badge is what the server says.
 */
export function useFileLock(project: string, file: DocumentShown) {
  const path = { project, document: file.id };
  const settled = {
    onSettled: () => {
      void refreshDocuments();
    },
  };
  const take = api.query.useMutation("post", lockPath, settled);
  const end = api.query.useMutation("delete", lockPath, settled);
  const ask = api.query.useMutation("post", `${lockPath}/ask-to-finish`, settled);
  return {
    take: () => {
      take.mutate({ params: { path }, body: { version: file.version } });
    },
    end: () => {
      end.mutate({ params: { path } });
    },
    ask: () => {
      ask.mutate({ params: { path } });
    },
    asked: ask.isSuccess,
    busy: take.isPending || end.isPending || ask.isPending,
    error: take.error ?? end.error ?? ask.error,
  };
}
