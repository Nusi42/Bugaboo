import type { MessageKey } from "@bugaboo/messages";
import type { ReactNode } from "react";

import type { DocumentKind, DocumentShown } from "./documents.ts";
import { sideParts, type SidePart } from "./side-parts.ts";

/** What a part of the side is given: the open document. */
export interface SidePartProps {
  readonly item: DocumentShown;
}

/** What draws a part of the side; it draws nothing where it has nothing for this document. */
export type SidePartView = (props: SidePartProps) => ReactNode;

/** The name of each part of the side, as its heading and its *Hide …* say it. */
export const sidePartName: Readonly<Record<SidePart, MessageKey>> = {
  [sideParts.contents]: "documents.on-this-page",
  [sideParts.related]: "documents.related-issues",
  [sideParts.details]: "documents.details",
  [sideParts.versions]: "documents.versions",
};

/** What draws a part of the side, and the kinds of document it is drawn for. */
export interface SidePartEntry {
  readonly view: SidePartView;
  readonly kinds: readonly DocumentKind[];
}

/** What draws each part, put by the part of the documents that builds it. */
const entries = new Map<SidePart, SidePartEntry>();

/** Puts what draws a part of the side: *On this page*, *Related issues*, *Details*, *Versions* (UX §4.8). */
export function setSidePart(which: SidePart, entry: SidePartEntry): void {
  entries.set(which, entry);
}

/** What draws a part of the side for a document of this kind, if anything does. */
export function sidePartView(which: SidePart, kind: DocumentKind): SidePartView | undefined {
  const entry = entries.get(which);
  return entry?.kinds.includes(kind) === true ? entry.view : undefined;
}
