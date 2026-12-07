import type { ReactNode } from "react";

import type { DocumentKind, DocumentShown } from "./documents.ts";

/** What the middle is given of an open document. */
export interface DocumentBodyProps {
  readonly item: DocumentShown;
}

/** What draws the body of one kind of document in the middle. */
export interface DocumentBody {
  readonly view: (props: DocumentBodyProps) => ReactNode;
}

/** The body of each kind, put by the part of the documents that draws it; nothing until then. */
const bodies = new Map<DocumentKind, DocumentBody>();

/**
 * Puts what draws the body of one kind of document: a folder's list and a page here, a file's preview, *Download*,
 * *Upload new version* and its lock where files are built (UX §4.8).
 */
export function setDocumentBody(kind: DocumentKind, body: DocumentBody): void {
  bodies.set(kind, body);
}

/** What draws the body of a document of this kind, if anything does. */
export function bodyEntryOf(kind: DocumentKind): DocumentBody | undefined {
  return bodies.get(kind);
}
