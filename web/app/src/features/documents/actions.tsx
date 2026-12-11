import { t } from "@bugaboo/messages";

import { changeDocument, createDocument, entryKind } from "./documents.ts";
import { addRowAction, type RowAction, type RowContext } from "./row-actions.ts";
import { MoveToWindow } from "./windows/MoveToWindow.tsx";
import { NameWindow } from "./windows/NameWindow.tsx";
import { NewPageWindow } from "./windows/NewPageWindow.tsx";
import { UploadWindow } from "./UploadWindow.tsx";

/** The folder something new goes into, with its name for the title of the window; `null` is the top. */
type Into = { readonly id: string; readonly name: string } | null;

/** What a new folder is called before the person names it. */
const NO_NAME = "";

/** Opens *New page* in a folder, or at the top. */
export function showNewPage(context: Pick<RowContext, "project" | "show">, folder: Into): void {
  context.show((close) => (
    <NewPageWindow project={context.project} folder={folder} onClose={close} />
  ));
}

/** Opens *Upload* of a first file into a folder, or at the top: the window of *Upload new version*, with no file before. */
export function showUpload(context: Pick<RowContext, "project" | "show">, folder: Into): void {
  context.show((close) => (
    <UploadWindow
      project={context.project}
      into={{ folder: folder?.id ?? null }}
      title={
        folder === null
          ? t("documents.upload-new-title")
          : t("documents.upload-new-in", { folder: folder.name })
      }
      onClose={close}
    />
  ));
}

/** Opens *New folder* in a folder, or at the top. */
export function showNewFolder(context: Pick<RowContext, "project" | "show">, folder: Into): void {
  context.show((close) => (
    <NameWindow
      title={
        folder === null
          ? t("documents.new-folder-title")
          : t("documents.new-folder-in", { folder: folder.name })
      }
      submit={t("documents.create-folder")}
      name={NO_NAME}
      onName={async (name) => {
        await createDocument(context.project, {
          kind: entryKind.folder,
          name,
          folder: folder?.id ?? null,
        });
      }}
      onClose={close}
    />
  ));
}

/** *New page here* on a folder. */
const newPageHere: RowAction = {
  id: "new-page-here",
  order: 0,
  actionOf: (context) =>
    context.mayChange && context.entry.kind === entryKind.folder
      ? {
          id: "new-page-here",
          label: t("documents.new-page-here"),
          onAction: () => {
            showNewPage(context, context.entry);
          },
        }
      : null,
};

/** *New folder here* on a folder. */
const newFolderHere: RowAction = {
  id: "new-folder-here",
  order: 10,
  actionOf: (context) =>
    context.mayChange && context.entry.kind === entryKind.folder
      ? {
          id: "new-folder-here",
          label: t("documents.new-folder-here"),
          onAction: () => {
            showNewFolder(context, context.entry);
          },
        }
      : null,
};

/** *Upload here* on a folder. */
const uploadHere: RowAction = {
  id: "upload-here",
  order: 15,
  actionOf: (context) =>
    context.mayChange && context.entry.kind === entryKind.folder
      ? {
          id: "upload-here",
          label: t("documents.upload-here"),
          onAction: () => {
            showUpload(context, context.entry);
          },
        }
      : null,
};

/** *Rename* on every row. */
const rename: RowAction = {
  id: "rename",
  order: 20,
  actionOf: ({ mayChange, entry, project, show }) =>
    mayChange
      ? {
          id: "rename",
          label: t("documents.rename"),
          onAction: () => {
            show((close) => (
              <NameWindow
                title={t("documents.rename-title", { name: entry.name })}
                submit={t("documents.rename")}
                name={entry.name}
                onName={async (name) => {
                  await changeDocument(project, entry, { name });
                }}
                onClose={close}
              />
            ));
          },
        }
      : null,
};

/** *Move to …* on every row: the typed way of a drag in the tree. */
const moveTo: RowAction = {
  id: "move-to",
  order: 30,
  actionOf: ({ mayChange, entry, parent, project, show }) =>
    mayChange
      ? {
          id: "move-to",
          label: t("documents.move-to"),
          onAction: () => {
            show((close) => (
              <MoveToWindow project={project} entry={entry} parent={parent} onClose={close} />
            ));
          },
        }
      : null,
};

/**
 * The entries of the menu of a row of the tree that this package offers (UX §4.8), each for a person who may change
 * the documents of the project.
 */
export function registerRowActions(): void {
  for (const action of [newPageHere, newFolderHere, uploadHere, rename, moveTo]) {
    addRowAction(action);
  }
}
