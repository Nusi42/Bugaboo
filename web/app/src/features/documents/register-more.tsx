import { t } from "@bugaboo/messages";

import { deleteEntry } from "./delete-entry.ts";
import { FileView } from "./FileView.tsx";
import { setDocumentBody } from "./bodies.ts";
import { entryKind, type DocumentKind } from "./documents.ts";
import { RestrictedWindow } from "./RestrictedWindow.tsx";
import { addRowAction } from "./row-actions.ts";
import { sideParts } from "./side-parts.ts";
import { setSidePart } from "./side-registry.ts";
import { VersionsPanel } from "./VersionsPanel.tsx";

/** Where the entries of the menu of a row stand among the others. */
const ORDER = { restricted: 50, delete: 90 } as const;

/**
 * Puts what files, versions, restrictions and deleting add to the documents into their places: a file's preview with its
 * check and its lock in the middle, the versions in the side, and *Restricted …* and *Delete* in the menu of a row and of
 * the open document (UX §4.8). What is offered follows what the person holds in the project; the server decides again.
 */
export function registerFileParts(documents: readonly DocumentKind[]): void {
  setDocumentBody(entryKind.file, {
    view: ({ item }) => <FileView project={item.project.short_name} file={item} />,
  });
  setSidePart(sideParts.versions, {
    view: ({ item }) => <VersionsPanel project={item.project.short_name} document={item} />,
    kinds: documents,
  });
  addRowAction({
    id: "restricted",
    order: ORDER.restricted,
    actionOf: (context) =>
      context.permissions.includes("decide-roles")
        ? {
            id: "restricted",
            label: t("documents.restricted.menu"),
            onAction: () => {
              context.show((close) => (
                <RestrictedWindow project={context.project} id={context.entry.id} onClose={close} />
              ));
            },
          }
        : null,
  });
  addRowAction({
    id: "delete",
    order: ORDER.delete,
    actionOf: (context) =>
      context.permissions.includes("delete-documents")
        ? {
            id: "delete",
            label: t("documents.delete"),
            onAction: () => {
              void deleteEntry(context);
            },
          }
        : null,
  });
}
