// The texts of this area come along with its chunk (UX-07).
import "@bugaboo/messages/parts/documents";

import { lazyRouteComponent } from "@tanstack/react-router";

/**
 * The documents of a project (DOC-01, UX §4.8): the section with its tree, its pages and its side is loaded when it is
 * first opened, through its route, so the first page brings none of it (PERF-BUNDLE). The rest of this entry is what
 * other screens need of documents.
 */
export function loadDocumentSearchPage(): Promise<
  typeof import("./search/DocumentSearchPage.tsx")
> {
  return import("./search/DocumentSearchPage.tsx");
}

export function loadDocumentsPage(): Promise<typeof import("./DocumentsPage.tsx")> {
  return import("./DocumentsPage.tsx");
}

/** The editor of a ready-made page, for *Organization settings › Ready-made pages*: loaded when it is opened. */
export const ReadyMadeEditor = lazyRouteComponent(
  () => import("./page/ReadyMadeEditor.tsx"),
  "ReadyMadeEditor",
);

export {
  createReadyMadePage,
  deleteReadyMadePage,
  useReadyMadePage,
  useReadyMadePages,
} from "./ready-made.ts";

/** The window that asks for a name: *New ready-made page* uses it as *New folder* and *Rename* do. */
export const NameWindow = lazyRouteComponent(
  () => import("./windows/NameWindow.tsx"),
  "NameWindow",
);
/** The trash of a project's documents, loaded when it is first opened. */
export function loadTrashPage(): Promise<typeof import("./TrashPage.tsx")> {
  return import("./TrashPage.tsx");
}
