import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  ariaCurrent,
  Icon,
  iconName,
  iconSize,
  ItemActions,
  partOf,
  part,
  ShowMoreOf,
  useHoldWhileReading,
  type IconName,
} from "@bugaboo/ui";
import { Button as TreeButton, Link } from "react-aria-components";

import { documentAddress } from "../../shared/document-address.ts";
import { messageOf } from "../../shared/errors.ts";
import { entryKind, useFolder, type Entry, type DocumentKind } from "./documents.ts";
import { rowActionsOf } from "./row-actions.ts";
import { mayChangeDocuments, useSection } from "./section.ts";
import { toggleFolder, useOpenFolders } from "./tree-state.ts";

/** The icon of each kind of row. */
const iconOf: Readonly<Record<DocumentKind, IconName>> = {
  folder: iconName.folder,
  page: iconName.page,
  file: iconName.file,
};

interface RowProps {
  readonly entry: Entry;
  /** The folder the row sits in; `null` at the top. */
  readonly parent: string | null;
}

/** One folder, page or file of the tree: a folder opens to what it holds; each has its *More*. */
function Row({ entry, parent }: RowProps) {
  const section = useSection();
  const open = useOpenFolders(section.project).includes(entry.id);
  const folder = entry.kind === entryKind.folder;
  const current = section.current === entry.id;
  const actions = rowActionsOf({
    project: section.project,
    entry,
    parent,
    mayChange: mayChangeDocuments(section),
    show: section.show,
  });
  return (
    <li {...partOf(part.column)}>
      <div {...partOf(part.documentTreeRow, { states: [current && "current"] })}>
        {folder ? (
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
        )}
        <Link
          {...partOf(part.documentTreeLink)}
          href={documentAddress(section.project, entry.id, entry.name)}
          {...(current ? { "aria-current": ariaCurrent.page } : {})}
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
      {folder && open ? <Branch folder={entry.id} /> : null}
    </li>
  );
}

/** What one folder holds (or the top), a page at a time; nothing counts what the reader does not see. */
export function Branch({ folder }: { readonly folder: string | null }) {
  const section = useSection();
  const { list, entries } = useFolder(section.project, folder);
  useHoldWhileReading(list.isLoading);
  if (list.isError) {
    return <Alert tone={alertTone.danger}>{messageOf(list.error)}</Alert>;
  }
  if (list.isPending) {
    return null;
  }
  if (entries.length === 0) {
    return (
      <p {...partOf(part.documentTreeNote)}>
        {folder === null ? t("documents.none") : t("documents.folder-empty")}
      </p>
    );
  }
  return (
    <>
      <ul {...partOf(part.list, { variants: ["tight", folder !== null && "inset"] })}>
        {entries.map((entry) => (
          <Row key={entry.id} entry={entry} parent={folder} />
        ))}
      </ul>
      <ShowMoreOf label={t("documents.show-more")} list={list} />
    </>
  );
}

/**
 * The tree of a project's documents (UX §4.8): its folders first, then its pages and files, by name, as the server
 * sorts them; a folder opens to what it holds, read when it is first opened. The open document is marked.
 */
export function DocumentTree() {
  return (
    <nav {...partOf(part.documentTree)} aria-label={t("documents.tree")}>
      <Branch folder={null} />
    </nav>
  );
}
