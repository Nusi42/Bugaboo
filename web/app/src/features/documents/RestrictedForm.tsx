import { t } from "@bugaboo/messages";
import { Alert, alertTone, partOf, part } from "@bugaboo/ui";
import { useState } from "react";

import { messageOf } from "../../shared/errors.ts";
import { FormWindow } from "../../shared/FormWindow.tsx";
import { windowForms } from "../../shared/window-forms.ts";
import type { DocumentShown } from "./documents.ts";
import { GroupPicker } from "./GroupPicker.tsx";
import { KeptFromAi } from "./KeptFromAi.tsx";
import { restrictionOf, useRestrict } from "./restriction.ts";

/**
 * The window with the folder or document as the server told it when the window opened. The groups and the version the save
 * names are of that one read, so a save never undoes a change made since: the server refuses it as stale instead.
 */
export function RestrictedForm({
  project,
  read,
  onClose,
}: {
  readonly project: string;
  readonly read: DocumentShown;
  readonly onClose: () => void;
}) {
  const [entry] = useState(read);
  const own = restrictionOf(entry);
  const [groups, setGroups] = useState<readonly string[]>(own.groups);
  const [keptFromAi, setKeptFromAi] = useState(own.keptFromAi);
  const restrict = useRestrict(project, entry);
  const folder = entry.kind === "folder";
  // Only a restricted folder is kept from AI: with no group chosen the choice is off and cannot be made.
  const restricted = groups.length > 0;
  return (
    <FormWindow
      form={windowForms.restricted}
      title={t("documents.restricted.title", { name: entry.name })}
      submit={t("common.save")}
      onSubmit={() => {
        restrict.send({ groups, keptFromAi: keptFromAi && restricted }, onClose);
      }}
      onClose={onClose}
      pending={restrict.busy}
    >
      <p {...partOf(part.muted)}>
        {folder ? t("documents.restricted.intro-folder") : t("documents.restricted.intro-document")}
      </p>
      {restrict.error === null ? null : (
        <Alert tone={alertTone.danger}>{messageOf(restrict.error)}</Alert>
      )}
      <GroupPicker entry={entry} chosen={groups} onChange={setGroups} />
      {folder ? (
        <KeptFromAi restricted={restricted} isSelected={keptFromAi} onChange={setKeptFromAi} />
      ) : null}
      <p {...partOf(part.muted)}>{t("documents.restricted.note")}</p>
    </FormWindow>
  );
}
