import { t } from "@bugaboo/messages";
import { Icon, iconName, iconSize, ItemActions, partOf, part, useLayout } from "@bugaboo/ui";
import { Button as TreeButton } from "react-aria-components";

import { dragKinds } from "../../shared/drag-kinds.ts";
import { useDragOf } from "../../shared/drop-of.ts";
import { entryKind, type Entry } from "./documents.ts";
import { EntryLink } from "./EntryLink.tsx";
import { rowActionsOf } from "./row-actions.ts";
import { mayChangeDocuments, useSection } from "./section.ts";
import { hold, toggleFolder, useOpenFolders } from "./tree-state.ts";

export interface TreeRowProps {
  readonly entry: Entry;
  /** The folders the row is in, from the top: the last is its folder; none at the top. */
  readonly above: readonly string[];
}

/** The arrow of a folder, which opens and closes what it holds; the room of one for a page or a file. */
function FolderToggle({ entry }: { readonly entry: Entry }) {
  const section = useSection();
  const open = useOpenFolders(section.project).includes(entry.id);
  return entry.kind === entryKind.folder ? (
    <TreeButton
      {...partOf(part.documentTreeToggle, { states: [open && "open"] })}
      aria-expanded={open}
      aria-label={t("documents.inside", { name: entry.name })}
      onPress={() => {
        toggleFolder(section.project, entry.id);
      }}
    >
      <Icon name={iconName.next} size={iconSize.small} />
    </TreeButton>
  ) : (
    <span {...partOf(part.documentTreeSpacer)} aria-hidden />
  );
}

/**
 * The line of a row of the tree: the arrow of a folder, the link with its icon and name, and *More* with the typed way
 * of the drag. A pointer drags the line as a whole; *Enter* follows the link and starts no drag (`hasDragButton`).
 */
export function TreeRowLine({ entry, above }: TreeRowProps) {
  const section = useSection();
  const parent = above.at(-1) ?? null;
  const mayChange = mayChangeDocuments(section);
  const phone = useLayout() === "phone";
  const drag = useDragOf(dragKinds.document.kind, entry.id, {
    enabled: mayChange && !phone,
    hasDragButton: true,
    onStart: () => {
      hold({ entry, parent });
    },
    onEnd: () => {
      hold(null);
    },
  });
  const actions = rowActionsOf({
    project: section.project,
    entry,
    parent,
    mayChange,
    permissions: section.permissions,
    show: section.show,
  });
  return (
    <div
      {...drag.dragProps}
      data-drag-id={entry.id}
      {...partOf(part.documentTreeLine, { states: [drag.isDragging && "dragging"] })}
    >
      <FolderToggle entry={entry} />
      <EntryLink entry={entry} />
      {actions.length === 0 ? null : (
        <ItemActions
          label={t("documents.more-of", { name: entry.name })}
          cancelLabel={t("common.cancel")}
          actions={actions}
        />
      )}
    </div>
  );
}
