// The texts of this area come along with its chunk (UX-07).
import "@bugaboo/messages/parts/issue-documents";

import { lazyRouteComponent } from "@tanstack/react-router";

import { addIssueBlock, issueSlots } from "../issues/index.ts";

// Loaded when an issue is first opened, so the first page stays small (coding-standards section 6).
const IssueDocumentsBlock = lazyRouteComponent(
  () => import("./IssueDocumentsBlock.tsx"),
  "IssueDocumentsBlock",
);

/**
 * Puts *Documents* into its slot of the issue page, after the related issues and the files (UX §4.4). It is an area of
 * its own, so the documents section and its texts load only when they are opened.
 */
export function registerIssueDocuments(): void {
  addIssueBlock(issueSlots.documents, {
    id: "documents",
    order: 0,
    component: IssueDocumentsBlock,
  });
}
