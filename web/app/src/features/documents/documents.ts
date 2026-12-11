import { dataOf, type Schema } from "@bugaboo/api-client";
import { useQuery } from "@tanstack/react-query";

import { api } from "../../shared/api.ts";
import { codeOf } from "../../shared/errors.ts";
import { documentKeys, refreshDocuments } from "../../shared/document-keys.ts";
import { linesFrom, pageSize, usePaged } from "../../shared/paged.ts";

/** The icon of each kind of entry (the one list is `shared/entry-icon.ts`). */
export { entryIcon } from "../../shared/entry-icon.ts";

/** A folder or a document as the reader sees it, with what they may do with it. */
export type DocumentShown = Schema<"DocumentItem">;

/** A folder, a page or a file. */
export type DocumentKind = Schema<"EntryKind">;

/** The kinds of what a folder holds, by name, so no screen writes the word itself. */
export const entryKind = {
  folder: "folder",
  page: "page",
  file: "file",
} as const satisfies Readonly<Record<string, DocumentKind>>;

/** One line of a folder: what the tree needs of a folder, a page or a file. */
export interface Entry {
  readonly id: string;
  readonly kind: DocumentKind;
  readonly name: string;
  /** Counts up with every change: a move or a rename is made on it. */
  readonly version: number;
  /** Whether it or a folder above it is restricted: the tree marks it quietly. */
  readonly restricted: boolean;
  /**
   * The lock for editing of a file: none held, or who holds it and who may do what with it. The list of a folder says it
   * for each file on the page.
   */
  readonly lock?: EntryLock | null;
}

/** What the menu and the badge of a file need of its lock for editing: who holds it and since when, and whether the person holds it and may end it. */
export type EntryLock = Pick<Schema<"EntryLockRef">, "mine" | "holder" | "since"> & {
  readonly mayUnlock: boolean;
};

/** The lock of an entry as the screens use it, from the lock the server shows. */
export function entryLockOf(
  lock: Pick<Schema<"EntryLockRef">, "mine" | "holder" | "since" | "may_unlock">,
): EntryLock {
  return { mine: lock.mine, holder: lock.holder, since: lock.since, mayUnlock: lock.may_unlock };
}

/** The line of an item of a folder, or nothing for an item that came without what a line needs. */
function entryOf(item: Schema<"DocumentEntryItem">): Entry | undefined {
  const { id, kind, name, version, restricted, lock } = item;
  if (
    id === undefined ||
    id === null ||
    kind === undefined ||
    kind === null ||
    name === undefined ||
    name === null ||
    version === undefined ||
    version === null
  ) {
    return undefined;
  }
  return {
    id,
    kind,
    name,
    version,
    restricted: restricted ?? false,
    lock: lock === undefined || lock === null ? null : entryLockOf(lock),
  };
}

/**
 * What one folder holds, or the top of the project's documents (`null`), a page at a time: the folders first, then the
 * pages and files, by name, as the server sorts them. A folder is read when it is first opened and kept while the
 * person works, so opening it again draws it at once.
 */
export function useFolder(project: string, folder: string | null) {
  const list = usePaged({
    queryKey: documentKeys.folder(project, folder),
    read: (after) =>
      api.client.GET("/api/v1/projects/{project}/documents", {
        params: {
          path: { project },
          query: { ...(folder === null ? {} : { folder }), ...after },
        },
      }),
  });
  return { list, entries: linesFrom(list.data?.pages, entryOf) };
}

/** The read of one folder or document, with a page's text and a file's links. */
export function documentQuery(project: string, id: string) {
  return {
    queryKey: documentKeys.one(project, id),
    queryFn: async () =>
      dataOf(
        await api.client.GET("/api/v1/projects/{project}/documents/{document}", {
          params: { path: { project, document: id } },
        }),
      ),
  };
}

/** One folder or document, with a page's text and a file's links. */
export function useDocument(project: string, id: string | undefined) {
  return useQuery({ ...documentQuery(project, id ?? ""), enabled: id !== undefined });
}

/** What is changed of a folder or a document: a new name, another folder (`null` is the top), or own fields. */
export type DocumentChange = Omit<Schema<"ChangeDocumentBody">, "version">;

/** Renames, moves or changes the own fields of a folder or a document, on the version the person looked at. */
export async function changeDocument(
  project: string,
  entry: Pick<Entry, "id" | "version">,
  change: DocumentChange,
): Promise<DocumentShown> {
  const changed = dataOf(
    await api.client.PATCH("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project, document: entry.id } },
      body: { ...change, version: entry.version },
    }),
  );
  await refreshDocuments();
  return changed;
}

/** What a new folder or page is: its kind, name and folder, and for a page what it starts from. */
export type NewDocument = Schema<"NewDocumentBody">;

/** Makes a folder or a page. */
export async function createDocument(project: string, body: NewDocument): Promise<DocumentShown> {
  const made = dataOf(
    await api.client.POST("/api/v1/projects/{project}/documents", {
      params: { path: { project } },
      body,
    }),
  );
  await refreshDocuments();
  return made;
}

/** One folder on the way from the top of the documents to a folder or document. */
export interface Step {
  readonly id: string;
  readonly name: string;
}

/** The folder with the address, or nothing when the reader may not see it (a path ends before such a folder). */
async function folderOrNothing(project: string, id: string): Promise<DocumentShown | undefined> {
  try {
    return dataOf(
      await api.client.GET("/api/v1/projects/{project}/documents/{document}", {
        params: { path: { project, document: id } },
      }),
    );
  } catch (error) {
    if (codeOf(error) === "resource.not-found") {
      return undefined;
    }
    throw error;
  }
}

/** The folders from the top down to the folder with the address, each read in turn from the one below it. */
async function pathTo(
  project: string,
  folder: string | null | undefined,
): Promise<readonly Step[]> {
  if (folder === null || folder === undefined) {
    return [];
  }
  const found = await folderOrNothing(project, folder);
  return found === undefined
    ? []
    : [...(await pathTo(project, found.folder)), { id: found.id, name: found.name }];
}

/**
 * The folders a folder or document is in, from the top: for the line above a page and to open the tree where it is.
 * The path ends at *Documents* before a folder the reader may not see (ADR-0051, decision 7).
 */
export function useFolderPath(project: string, item: DocumentShown | undefined) {
  return useQuery({
    queryKey: documentKeys.path(project, item?.id ?? ""),
    enabled: item !== undefined,
    queryFn: () => pathTo(project, item?.folder),
  });
}

/** Links a page or file to an issue by hand (*Link an issue*, DOC-04); the issue by its readable ID. */
export async function linkIssue(item: DocumentShown, issue: string): Promise<void> {
  dataOf(
    await api.client.PUT("/api/v1/projects/{project}/documents/{document}/issues/{issue}", {
      params: { path: { project: item.project.short_name, document: item.id, issue } },
    }),
  );
  await refreshDocuments();
}

/** Takes away a link made by hand; a page that names the issue stays linked to it. */
export async function unlinkIssue(item: DocumentShown, issue: string): Promise<void> {
  dataOf(
    await api.client.DELETE("/api/v1/projects/{project}/documents/{document}/issues/{issue}", {
      params: { path: { project: item.project.short_name, document: item.id, issue } },
    }),
  );
  await refreshDocuments();
}

/** The versions of a page or file, newest first, a page at a time: the side lists them, the head names the newest. */
export function useVersions(item: DocumentShown, enabled = true) {
  const project = item.project.short_name;
  return usePaged(
    {
      queryKey: documentKeys.versions(project, item.id),
      read: (after) =>
        api.client.GET("/api/v1/projects/{project}/documents/{document}/versions", {
          params: {
            path: { project, document: item.id },
            query: { limit: pageSize.short, ...after },
          },
        }),
    },
    { enabled },
  );
}
