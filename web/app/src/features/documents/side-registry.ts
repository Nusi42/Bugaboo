import type { MessageKey } from "@bugaboo/messages";
import type { ReactNode } from "react";

import type { DocumentShown } from "./documents.ts";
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

/** What draws each part, put by the part of the documents that builds it. */
const views = new Map<SidePart, SidePartView>();

/** Puts what draws a part of the side: *On this page*, *Related issues*, *Details*, *Versions* (UX §4.8). */
export function setSidePart(which: SidePart, view: SidePartView): void {
  views.set(which, view);
}

/** What draws a part of the side, if anything does. */
export function sidePartView(which: SidePart): SidePartView | undefined {
  return views.get(which);
}
