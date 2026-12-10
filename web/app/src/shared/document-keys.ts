import { queryClient } from "./query-client.ts";

/**
 * The keys of what the documents of a project keep in the query cache (DOC-01). They are written here and not in
 * `shared/query-keys.ts`, which is as long as a file may be; every screen that reads or changes a folder, a page or a
 * file goes through these, so a change in one place shows in the others (the tree, the page, an issue's *Documents*).
 */
export const documentKeys = {
  all: ["documents"],
  /** What one folder holds; `null` is the top of the project's documents. */
  folder: (project: string, folder: string | null) => ["documents", "folder", project, folder],
  /** One folder or document. */
  one: (project: string, id: string) => ["documents", "one", project, id],
  /** The folders a folder or document is in, from the top. */
  path: (project: string, id: string) => ["documents", "path", project, id],
  /** The issues one document is linked to (*Related issues*). */
  issues: (project: string, id: string) => ["documents", "issues", project, id],
  /** The versions of one document. */
  versions: (project: string, id: string) => ["documents", "versions", project, id],
  /** The words of a text file, read for *Compare*; the key is the signed link of that version of the file. */
  fileText: (link: string) => ["documents", "file-text", link],
  /** What is in the trash of a project. */
  trash: (project: string) => ["documents", "trash", project],
  /** The documents linked to one issue. */
  ofIssue: (issue: string) => ["documents", "of-issue", issue],
  /** The hits of *Search documents* for some words, in one project or in all (`null`). */
  search: (project: string | null, words: string) => ["documents", "search", project, words],
  /** The ready-made pages of the organization. */
  readyMade: () => ["documents", "ready-made"],
  /** One ready-made page with its text. */
  readyMadePage: (id: string) => ["documents", "ready-made", id],
} as const;

/**
 * Reads again what the screens show of documents after a change: the folders, the open document and an issue's
 * *Documents* may all name what changed. What is on screen stays until the new answer is there.
 */
export async function refreshDocuments(): Promise<void> {
  await queryClient.invalidateQueries({ queryKey: documentKeys.all });
}
