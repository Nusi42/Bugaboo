// The texts of this area come along with its chunk (UX-07).
import "@bugaboo/messages/parts/documents";

/**
 * The documents of a project (DOC-01, UX §4.8): the section with its tree, its pages and its side is loaded when it is
 * first opened, through its route, so the first page brings none of it (PERF-BUNDLE). The rest of this entry is what
 * other screens need of documents.
 */
export function loadDocumentsPage(): Promise<typeof import("./DocumentsPage.tsx")> {
  return import("./DocumentsPage.tsx");
}
