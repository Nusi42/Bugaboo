import { registerRowActions } from "./actions.tsx";
import { setDocumentBody } from "./bodies.ts";
import { FileDownload, FolderView, PageReading } from "./DocumentBodies.tsx";
import { entryKind } from "./documents.ts";
import { sideParts } from "./side-parts.ts";
import { setSidePart } from "./side-registry.ts";
import { ContentsPart, VersionsPart } from "./SideParts.tsx";
import { DetailsPart } from "./side/DetailsPart.tsx";
import { RelatedPart } from "./side/RelatedPart.tsx";

/** Puts what this package draws of an open document into its places: the bodies and the parts of the side (UX §4.8). */
export function registerDocumentParts(): void {
  setDocumentBody(entryKind.folder, { view: FolderView });
  setDocumentBody(entryKind.page, { view: PageReading });
  setDocumentBody(entryKind.file, { view: FileDownload });
  setSidePart(sideParts.contents, ContentsPart);
  setSidePart(sideParts.related, RelatedPart);
  setSidePart(sideParts.details, DetailsPart);
  setSidePart(sideParts.versions, VersionsPart);
  registerRowActions();
}
