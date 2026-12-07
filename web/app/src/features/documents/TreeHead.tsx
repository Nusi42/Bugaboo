import { t } from "@bugaboo/messages";
import {
  ActionMenu,
  Button,
  Icon,
  iconName,
  iconSize,
  partOf,
  part,
  type ActionMenuTriggerProps,
} from "@bugaboo/ui";

import { showNewFolder, showNewPage } from "./actions.tsx";
import { mayChangeDocuments, useSection } from "./section.ts";

/** The button that opens *New*: a plus and the word. */
function NewButton({ label, onOpen }: ActionMenuTriggerProps) {
  return (
    <Button {...(onOpen === undefined ? {} : { onPress: onOpen })}>
      <Icon name={iconName.plus} size={iconSize.small} />
      {label}
    </Button>
  );
}

/**
 * What stands above the tree (UX §4.8): *+ New*, which offers a page and a folder at the top of the documents, for a
 * person who may change them. Inside a folder the same is in the folder's *More*.
 */
export function TreeHead() {
  const section = useSection();
  if (!mayChangeDocuments(section)) {
    return null;
  }
  return (
    <div {...partOf(part.documentsTreeHead)}>
      <ActionMenu
        label={t("documents.new")}
        cancelLabel={t("common.cancel")}
        trigger={NewButton}
        actions={[
          {
            id: "page",
            label: t("documents.new-page"),
            onAction: () => {
              showNewPage(section, null);
            },
          },
          {
            id: "folder",
            label: t("documents.new-folder"),
            onAction: () => {
              showNewFolder(section, null);
            },
          },
        ]}
      />
    </div>
  );
}
