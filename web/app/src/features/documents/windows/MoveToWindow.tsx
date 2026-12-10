import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  Button,
  buttonLook,
  Icon,
  iconName,
  iconSize,
  partOf,
  part,
  live,
} from "@bugaboo/ui";
import { useId, useState } from "react";

import { FormWindow } from "../../../shared/FormWindow.tsx";
import { windowForms } from "../../../shared/window-forms.ts";
import { changeDocument, entryKind, useFolder, type Entry, type Step } from "../documents.ts";
import { useSending } from "./sending.ts";

export interface MoveToWindowProps {
  readonly project: string;
  readonly entry: Entry;
  /** The folder it is in now; `null` at the top. */
  readonly parent: string | null;
  readonly onClose: () => void;
}

/** The folders inside the folder that is open in the window, each of which opens; never the one being moved. */
function Folders({
  project,
  at,
  moved,
  onOpen,
}: {
  readonly project: string;
  readonly at: string | null;
  readonly moved: string;
  readonly onOpen: (step: Step) => void;
}) {
  const { entries } = useFolder(project, at);
  const folders = entries.filter((one) => one.kind === entryKind.folder && one.id !== moved);
  return (
    <ul {...partOf(part.list, { variants: ["tight"] })}>
      {folders.map((folder) => (
        <li key={folder.id}>
          <Button
            look={buttonLook.quiet}
            aria-label={t("documents.open-folder", { name: folder.name })}
            onPress={() => {
              onOpen({ id: folder.id, name: folder.name });
            }}
          >
            <Icon name={iconName.folder} size={iconSize.small} />
            {folder.name}
          </Button>
        </li>
      ))}
    </ul>
  );
}

/**
 * *Move to …* (UX §4.8, TEST-A11Y): the typed way of a drag in the tree. The window walks the folders from the top,
 * one at a time, and moves the folder or document into the one that is open. A folder is never offered inside
 * itself, so it cannot be moved into itself or a folder inside it.
 */
export function MoveToWindow({ project, entry, parent, onClose }: MoveToWindowProps) {
  const [path, setPath] = useState<readonly Step[]>([]);
  const at = path.at(-1)?.id ?? null;
  const above = path.at(-2);
  const same = at === parent;
  const sameNote = useId();
  // Moving it where it is would change nothing: *Move here* is off there, and the window says why.
  const sending = useSending(async () => {
    await changeDocument(project, entry, { folder: at });
  }, onClose);
  return (
    <FormWindow
      form={windowForms.moveDocument}
      title={t("documents.move-title", { name: entry.name })}
      submit={t("documents.move-here")}
      nothingToDo={same ? sameNote : undefined}
      onSubmit={sending.send}
      onClose={onClose}
    >
      <p {...partOf(part.documentMovePlace)}>
        {path.length === 0 ? null : (
          <Button
            look={buttonLook.quiet}
            onPress={() => {
              setPath(path.slice(0, -1));
            }}
          >
            {t("documents.up", { name: above?.name ?? t("documents.top") })}
          </Button>
        )}
        <span>{path.at(-1)?.name ?? t("documents.top")}</span>
      </p>
      <Folders
        project={project}
        at={at}
        moved={entry.id}
        onOpen={(step) => {
          setPath([...path, step]);
        }}
      />
      {/* Always there and polite, so a screen reader says it once a folder opens where the thing already is. */}
      <p id={sameNote} {...partOf(part.muted)} aria-live={live.polite}>
        {same ? t("documents.drop-same") : null}
      </p>
      {sending.problem === undefined ? null : (
        <Alert tone={alertTone.danger}>{sending.problem}</Alert>
      )}
    </FormWindow>
  );
}
