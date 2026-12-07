import { t } from "@bugaboo/messages";

import { deleteEntry } from "./delete-entry.ts";
import { lockAction } from "./lock-action.ts";
import { RestrictedWindow } from "./RestrictedWindow.tsx";
import { addRowAction } from "./row-actions.ts";

/** Where the entries of the menu of a row stand among the others. */
const ORDER = { restricted: 50, delete: 90 } as const;

/**
 * Adds *Lock for editing* / *Unlock*, *Restricted …* and *Delete* to the menu of a row of the tree and of the open
 * document (UX §4.8). What is offered follows what the person holds in the project; the server decides again.
 */
export function registerFileActions(): void {
  addRowAction(lockAction);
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
