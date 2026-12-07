// The texts of this area come along with its chunk (UX-07).
import "@bugaboo/messages/parts/documents";

import { lazyRouteComponent } from "@tanstack/react-router";

import { addIssueBlock, issueSlots } from "../issues/index.ts";

/**
 * The documents of a project (DOC-01, UX §4.8): the section with its tree, its pages and its side is loaded when it is
 * first opened, through its route, so the first page brings none of it (PERF-BUNDLE). The rest of this entry is what
 * other screens need of documents.
 */
export function loadDocumentsPage(): Promise<typeof import("./DocumentsPage.tsx")> {
  return import("./DocumentsPage.tsx");
}

// Loaded when an issue is first opened, so the first page stays small (coding-standards section 6).
const IssueDocumentsBlock = lazyRouteComponent(
  () => import("./IssueDocumentsBlock.tsx"),
  "IssueDocumentsBlock",
);

/** Puts *Documents* into its slot of the issue page, after the related issues and the files (UX §4.4). */
export function registerDocumentBlocks(): void {
  addIssueBlock(issueSlots.documents, {
    id: "documents",
    order: 0,
    component: IssueDocumentsBlock,
  });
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
