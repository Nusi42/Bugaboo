import { useNavigate } from "@tanstack/react-router";
import { useEffect } from "react";

import { documentAddress, nameInAddress } from "../../shared/document-address.ts";
import { entryKind, useFolderPath, type DocumentShown } from "./documents.ts";
import { entryOfItem, rowActionsOf } from "./row-actions.ts";
import { mayChangeDocuments, useSection } from "./section.ts";
import { openFolders } from "./tree-state.ts";

/**
 * Puts the name of now after the address of the document, without a new entry in the history of the browser: an
 * address with an old name, or with none, opens the document and then reads well (ADR-0051, decision 2). The name is
 * only ever taken from a document the reader was given, so no address names one they may not see.
 */
export function useNameInAddress(item: DocumentShown, name: string | undefined): void {
  const navigate = useNavigate();
  const wanted = nameInAddress(item.name);
  const address = documentAddress(item.project.short_name, item.id, item.name);
  useEffect(() => {
    if (name !== wanted) {
      void navigate({ href: address, replace: true });
    }
  }, [name, wanted, address, navigate]);
}

/** Opens the folders the document is in, and an open folder itself, so the tree shows where it is. */
export function useTreeOpenAt(item: DocumentShown): void {
  const path = useFolderPath(item.project.short_name, item);
  const project = item.project.short_name;
  const own = item.kind === entryKind.folder ? item.id : undefined;
  useEffect(() => {
    const folders = (path.data ?? []).map((step) => step.id);
    openFolders(project, own === undefined ? folders : [...folders, own]);
  }, [path.data, project, own]);
}

/** The menu of the open document: the same entries as its row of the tree. */
export function useActionsOf(item: DocumentShown) {
  const section = useSection();
  return rowActionsOf({
    project: section.project,
    entry: entryOfItem(item),
    parent: item.folder ?? null,
    mayChange: mayChangeDocuments(section),
    permissions: section.permissions,
    show: section.show,
  });
}
