import type { Schema } from "@bugaboo/api-client";

import { api } from "../../shared/api.ts";
import { queryClient } from "../../shared/query-client.ts";
import { documentQuery } from "./documents.ts";

/** One version of a document. */
export type VersionItem = Schema<"DocumentVersionItem">;
/** The file of a file: its newest version, with its virus check. */
export type FileBody = Schema<"DocumentFileBody">;
/** The lock for editing of a file. */
export type FileLock = Schema<"FileLockItem">;
/** A folder or a document in the trash. */
export type TrashedItem = Schema<"DocumentTrashedItem">;

/** Two versions of a document side by side (*Compare*), by their numbers. */
export function compareOptions(project: string, document: string, from: number, to: number) {
  return api.query.queryOptions("get", "/api/v1/projects/{project}/documents/{document}/compare", {
    params: { path: { project, document }, query: { from, to } },
  });
}

/**
 * The link that downloads a file, read again just before it is used: it is good for five minutes only and is judged again
 * when it is used. None when the file has gone.
 */
export async function freshDownloadLink(
  project: string,
  document: string,
): Promise<string | undefined> {
  const fresh = await queryClient.query({ ...documentQuery(project, document), staleTime: 0 });
  return fresh.file?.download_url;
}
