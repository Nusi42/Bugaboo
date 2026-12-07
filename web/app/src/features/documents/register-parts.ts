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
  const documents = [entryKind.page, entryKind.file];
  setSidePart(sideParts.contents, { view: ContentsPart, kinds: [entryKind.page] });
  setSidePart(sideParts.related, { view: RelatedPart, kinds: documents });
  setSidePart(sideParts.details, { view: DetailsPart, kinds: documents });
  setSidePart(sideParts.versions, { view: VersionsPart, kinds: documents });
  registerRowActions();
}
