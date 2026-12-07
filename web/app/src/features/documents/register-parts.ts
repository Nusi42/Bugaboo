import { registerRowActions } from "./actions.tsx";
import { setDocumentBody } from "./bodies.ts";
import { FolderView, PageReading } from "./DocumentBodies.tsx";
import { entryKind } from "./documents.ts";
import { registerFileActions } from "./register-actions.tsx";
import { registerFileParts } from "./register-more.tsx";
import { sideParts } from "./side-parts.ts";
import { setSidePart } from "./side-registry.ts";
<<<<<<< HEAD
=======
import { registerFileActions } from "./register-actions.tsx";
import { registerFileActions } from "./register-actions.tsx";
import { registerFileParts } from "./register-more.tsx";
>>>>>>> 7b3e8e642 (feat(documents): mark restricted entries and lock files from the menu)
import { ContentsPart } from "./SideParts.tsx";
import { DetailsPart } from "./side/DetailsPart.tsx";
import { RelatedPart } from "./side/RelatedPart.tsx";

/** Puts what this package draws of an open document into its places: the bodies and the parts of the side (UX §4.8). */
export function registerDocumentParts(): void {
  setDocumentBody(entryKind.folder, { view: FolderView });
  setDocumentBody(entryKind.page, { view: PageReading });
  const documents = [entryKind.page, entryKind.file];
  setSidePart(sideParts.contents, { view: ContentsPart, kinds: [entryKind.page] });
  setSidePart(sideParts.related, { view: RelatedPart, kinds: documents });
  setSidePart(sideParts.details, { view: DetailsPart, kinds: documents });
  registerRowActions();
<<<<<<< HEAD
  registerFileParts(documents);
  registerFileActions();
=======
  registerFileParts();
  registerFileActions();
>>>>>>> 7b3e8e642 (feat(documents): mark restricted entries and lock files from the menu)
}
