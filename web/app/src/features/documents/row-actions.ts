import type { MenuAction } from "@bugaboo/ui";
import type { ReactNode } from "react";

import type { PermissionKey } from "../../shared/permissions.ts";
import { orderedRegistry, type Ordered } from "../../shared/ordered-registry.ts";
import type { DocumentShown, Entry } from "./documents.ts";

/** A window that an action opens over the documents: it is given the way to close it. */
export type WindowOf = (close: () => void) => ReactNode;

/** What an action of a row knows: the project, the folder or document of the row, and where it sits. */
export interface RowContext {
  /** The short name of the project. */
  readonly project: string;
  readonly entry: Entry;
  /** The folder the row sits in; `null` at the top. */
  readonly parent: string | null;
  /** Whether the person may change the documents of the project (*Change documents*). */
  readonly mayChange: boolean;
  /** What the person holds in the project: the entries that need more than *Change documents* are offered by it. */
  readonly permissions: readonly PermissionKey[];
  /** Opens a window over the documents. */
  readonly show: (window: WindowOf) => void;
}

/** An entry of the *More* menu of a row of the tree, or of the open document. */
export interface RowAction extends Ordered {
  /** The entry for this row, or nothing where it is not offered (the person may not do it). */
  readonly actionOf: (context: RowContext) => MenuAction | null;
}

const actions = orderedRegistry<RowAction>();

/**
 * Adds an entry to the *More* menu of every row of the tree (UX §4.8): *Rename* and *Move to …* here, and the entries
 * of files, versions, the trash and *Restricted …* from where they are built. Each typed way of a drag is one of them.
 */
export function addRowAction(action: RowAction): void {
  actions.add(action);
}

/** The entries of the menu of one row, in their order. */
export function rowActionsOf(context: RowContext): readonly MenuAction[] {
  return actions.all().flatMap((action) => action.actionOf(context) ?? []);
}

/** The row of an open document, for the menu of its page. */
export function entryOfItem(item: DocumentShown): Entry {
  const { restriction, lock } = item;
  return {
    id: item.id,
    kind: item.kind,
    name: item.name,
    version: item.version,
    restricted: restriction.own !== undefined || restriction.restricted_above,
    lock:
      lock === undefined || lock === null ? null : { mine: lock.mine, mayUnlock: lock.may_unlock },
  };
}
