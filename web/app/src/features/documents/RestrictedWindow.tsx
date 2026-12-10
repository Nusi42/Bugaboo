import { t } from "@bugaboo/messages";
import { Alert, alertTone, Button, buttonLook, Checkbox, partOf, part, Window } from "@bugaboo/ui";
import { useState } from "react";

import { messageOf } from "../../shared/errors.ts";
import { FormWindow } from "../../shared/FormWindow.tsx";
import { useWindowProps } from "../../shared/use-window-props.ts";
import { windowForms } from "../../shared/window-forms.ts";
import { useDocument, type DocumentShown } from "./documents.ts";
import { GroupPicker } from "./GroupPicker.tsx";
import { restrictionOf, useRestrict } from "./restriction.ts";

/** The window with the folder or document as the server tells it now. */
function RestrictedForm({
  project,
  entry,
  onClose,
}: {
  readonly project: string;
  readonly entry: DocumentShown;
  readonly onClose: () => void;
}) {
  const own = restrictionOf(entry);
  const [groups, setGroups] = useState<readonly string[]>(own.groups);
  const [keptFromAi, setKeptFromAi] = useState(own.keptFromAi);
  const restrict = useRestrict(project, entry);
  const folder = entry.kind === "folder";
  return (
    <FormWindow
      form={windowForms.restricted}
      title={t("documents.restricted.title", { name: entry.name })}
      submit={t("common.save")}
      onSubmit={() => {
        restrict.send({ groups, keptFromAi }, onClose);
      }}
      onClose={onClose}
    >
      <p {...partOf(part.muted)}>
        {folder ? t("documents.restricted.intro-folder") : t("documents.restricted.intro-document")}
      </p>
      {restrict.error === null ? null : (
        <Alert tone={alertTone.danger}>{messageOf(restrict.error)}</Alert>
      )}
      <GroupPicker entry={entry} chosen={groups} onChange={setGroups} />
      {folder ? (
        <div {...partOf(part.documentsOption)}>
          <Checkbox
            label={t("documents.restricted.kept-from-ai")}
            isSelected={keptFromAi}
            onChange={setKeptFromAi}
          />
        </div>
      ) : null}
      <p {...partOf(part.muted)}>{t("documents.restricted.note")}</p>
    </FormWindow>
  );
}

/** The window when the folder or document could not be read: it says why, in the server's words, and closes. */
function RestrictedFailed({
  error,
  onClose,
}: {
  readonly error: unknown;
  readonly onClose: () => void;
}) {
  return (
    <Window
      {...useWindowProps(windowForms.restricted)}
      title={t("documents.restricted.title-failed")}
      isOpen
      onOpenChange={(isOpen) => {
        if (!isOpen) {
          onClose();
        }
      }}
      footer={
        <Button look={buttonLook.quiet} onPress={onClose}>
          {t("common.close")}
        </Button>
      }
    >
      <Alert tone={alertTone.danger}>{messageOf(error)}</Alert>
    </Window>
  );
}

/**
 * *Restricted* of a folder or a document (DOC-03, M11-Q1): the groups whose people see it and what is inside it, and for a
 * folder *Never sent to AI*. Offered only to a person who decides who has which role in the project; the folder or
 * document is read as it is now, so the window starts from what is set. It narrows and never gives more: the server
 * refuses a group the folder above does not have, in words. No group takes the restriction away.
 */
export function RestrictedWindow({
  project,
  id,
  onClose,
}: {
  readonly project: string;
  readonly id: string;
  readonly onClose: () => void;
}) {
  const read = useDocument(project, id);
  if (read.isError) {
    return <RestrictedFailed error={read.error} onClose={onClose} />;
  }
  return read.data === undefined ? null : (
    <RestrictedForm project={project} entry={read.data} onClose={onClose} />
  );
}
