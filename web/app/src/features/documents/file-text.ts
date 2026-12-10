import { useQuery } from "@tanstack/react-query";

import { api } from "../../shared/api.ts";
import { documentKeys } from "../../shared/document-keys.ts";
import type { FileBody } from "./reads.ts";

/** The longest text file, in bytes, whose words *Compare* reads; a longer one is shown as a file. */
const TEXT_COMPARE_MAX_BYTES = 200_000;

/** The part of an address of a download that names the file: the signed link. */
const linkOf = (url: string): string => url.slice(url.lastIndexOf("/") + 1);

/**
 * Whether the words of a file can be compared like a page: a plain text file (the server says so, as it has read its
 * words), that may be given, of a size that is read at once.
 */
export function isTextFile(file: FileBody | null | undefined): file is FileBody {
  return (
    file !== undefined &&
    file !== null &&
    file.given &&
    file.plain_text &&
    file.size <= TEXT_COMPARE_MAX_BYTES
  );
}

/** The words of a text file, through its signed link; nothing for a file that is not one. */
export function useFileText(file: FileBody | null | undefined) {
  const link = isTextFile(file) ? linkOf(file.download_url) : undefined;
  return useQuery({
    queryKey: documentKeys.fileText(link ?? ""),
    enabled: link !== undefined,
    queryFn: async () => {
      const answer = await api.client.GET("/api/v1/document-files/{file}", {
        params: { path: { file: link ?? "" } },
        parseAs: "text",
      });
      return answer.data ?? "";
    },
  });
}

/** The words of two versions of a text file, once both are read: `pending` while they are on their way. */
export function useWordsOfFiles(
  from: FileBody | null | undefined,
  to: FileBody | null | undefined,
): { readonly pending: boolean; readonly words: readonly [string, string] | undefined } {
  const both = isTextFile(from) && isTextFile(to);
  const before = useFileText(both ? from : undefined);
  const after = useFileText(both ? to : undefined);
  if (!both || before.isError || after.isError) {
    return { pending: false, words: undefined };
  }
  return before.data === undefined || after.data === undefined
    ? { pending: true, words: undefined }
    : { pending: false, words: [before.data, after.data] };
}
