import { t } from "@bugaboo/messages";
import {
  ActionMenu,
  Button,
  Icon,
  iconName,
  Link,
  iconSize,
  partOf,
  part,
  type ActionMenuTriggerProps,
} from "@bugaboo/ui";

import { addressInProject, paths } from "../../shared/paths.ts";
import { showNewFolder, showNewPage, showUpload } from "./actions.tsx";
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
 * What stands above the tree (UX §4.8): *+ New*, which offers a page, a folder and an upload at the top of the documents, for a
 * person who may change them. Inside a folder the same is in the folder's *More*.
 */
export function TreeHead() {
  const section = useSection();
  return (
    <div {...partOf(part.documentsTreeHead)}>
      <Link href={addressInProject(paths.projectDocumentsTrash, section.project)}>
        {t("documents.trash.nav")}
      </Link>
      {mayChangeDocuments(section) ? (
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
            {
              id: "upload",
              label: t("documents.upload-new"),
              onAction: () => {
                showUpload(section, null);
              },
            },
          ]}
        />
      ) : null}
    </div>
  );
}
