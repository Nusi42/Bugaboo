import { FileView } from "./FileView.tsx";
import { setDocumentBody } from "./bodies.ts";
import { entryKind, type DocumentKind } from "./documents.ts";
import { sideParts } from "./side-parts.ts";
import { setSidePart } from "./side-registry.ts";
import { registerFileActions } from "./register-actions.tsx";
import { VersionsPanel } from "./VersionsPanel.tsx";

/**
 * Puts what files and versions add to the documents into their places: a file's preview with its check and its lock in
 * the middle, the versions in the side, and the entries of the menu of a row (UX §4.8).
 */
export function registerFileParts(documents: readonly DocumentKind[]): void {
  setDocumentBody(entryKind.file, {
    view: ({ item }) => <FileView project={item.project.short_name} file={item} />,
  });
  setSidePart(sideParts.versions, {
    view: ({ item }) => <VersionsPanel project={item.project.short_name} document={item} />,
    kinds: documents,
  });
  registerFileActions();
}
