import { useQuery } from "@tanstack/react-query";

import { useWordsOfFiles } from "./file-text.ts";
import { compareOptions } from "./reads.ts";

/**
 * The two versions *Compare* shows, and what waits for them: for two text files their words are read as well, so the window
 * opens whole and does not grow after it is shown. `ready` is also true when the read failed, as there is nothing more to
 * wait for.
 */
export function useCompared(project: string, document: string, older: number, newer: number) {
  const compared = useQuery(compareOptions(project, document, older, newer));
  const files = useWordsOfFiles(compared.data?.from.file, compared.data?.to.file);
  return {
    compared,
    words: files.words,
    ready: (compared.data !== undefined && !files.pending) || compared.isError,
  };
}
