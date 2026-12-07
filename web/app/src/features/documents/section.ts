import { createContext, use } from "react";

import type { PermissionKey } from "../../shared/permissions.ts";
import type { WindowOf } from "./row-actions.ts";

/** What every part of the documents section knows: the project, what the person may do, and what is open. */
export interface Section {
  /** The short name of the project. */
  readonly project: string;
  /** What the person holds in the project; the server decides again at every change. */
  readonly permissions: readonly PermissionKey[];
  /** The address of the folder or document that is open; none at the top. */
  readonly current: string | undefined;
  /** Opens a window over the documents. */
  readonly show: (window: WindowOf) => void;
}

/** The section of the documents of one project, given to its tree, its page and its side. */
export const SectionContext = createContext<Section | null>(null);

/** The section the part stands in. Only the documents section draws its parts. */
export function useSection(): Section {
  const section = use(SectionContext);
  if (section === null) {
    throw new Error("A part of the documents stands outside their section.");
  }
  return section;
}

/** Whether the person may make, rename and move folders and documents of the project (*Change documents*). */
export function mayChangeDocuments(section: Section): boolean {
  return section.permissions.includes("change-documents");
}
