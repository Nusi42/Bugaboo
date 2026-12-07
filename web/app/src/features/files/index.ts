import "@bugaboo/messages/parts/files";
import { lazyRouteComponent } from "@tanstack/react-router";

import { addIssueBlock, issueSlots } from "../issues/index.ts";

// Loaded when an issue is first opened, so the first page stays small (coding-standards section 6).
const FilesBlock = lazyRouteComponent(() => import("./FilesBlock.tsx"), "FilesBlock");

/** Puts *Files* into its slot of the issue page, after the related issues (M4 WP-05). */
export function registerFileBlocks(): void {
  addIssueBlock(issueSlots.files, {
    id: "files",
    order: 0,
    component: FilesBlock,
  });
}

export { ChosenFilesPicker } from "./ChosenFilesPicker.tsx";
export { useChosenFiles, type ChosenFiles } from "./chosen-files.ts";
export { useAddFiles } from "./transfers.ts";
// What the files of the documents send their parts with: the same transfer, with its own start and finish.
export { uploadParts } from "./connection.ts";
export { isTemporary, pause, sendFile, type Sized, type Transport } from "./transfer.ts";
export { CheckNote } from "./CheckNote.tsx";
export { CommentFiles } from "./CommentFiles.tsx";
