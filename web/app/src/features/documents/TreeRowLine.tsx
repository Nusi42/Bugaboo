import { t } from "@bugaboo/messages";
import {
  ariaCurrent,
  Icon,
  iconName,
  iconSize,
  ItemActions,
  partOf,
  part,
  useLayout,
  type IconName,
} from "@bugaboo/ui";
import { Button as TreeButton, Link } from "react-aria-components";

import { documentAddress } from "../../shared/document-address.ts";
import { dragKinds } from "../../shared/drag-kinds.ts";
import { useDragOf } from "../../shared/drop-of.ts";
import { entryKind, type DocumentKind, type Entry } from "./documents.ts";
import { rowActionsOf } from "./row-actions.ts";
import { mayChangeDocuments, useSection } from "./section.ts";
import { hold, toggleFolder, useOpenFolders } from "./tree-state.ts";

/** The icon of each kind of row. */
const iconOf: Readonly<Record<DocumentKind, IconName>> = {
  folder: iconName.folder,
  page: iconName.page,
  file: iconName.file,
};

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
    show: section.show,
  });
  return (
    <div
      {...drag.dragProps}
      data-drag-id={entry.id}
      {...partOf(part.documentTreeLine, { states: [drag.isDragging && "dragging"] })}
    >
      <FolderToggle entry={entry} />
      <Link
        {...partOf(part.documentTreeLink)}
        href={documentAddress(section.project, entry.id, entry.name)}
        {...(section.current === entry.id ? { "aria-current": ariaCurrent.page } : {})}
      >
        <Icon name={iconOf[entry.kind]} size={iconSize.small} />
        <span {...partOf(part.wrap)}>{entry.name}</span>
      </Link>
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
