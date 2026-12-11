import { t } from "@bugaboo/messages";
import { Alert, alertTone, buttonLook, Checkbox, ConfirmDialog, partOf, part } from "@bugaboo/ui";

import { messageOf } from "../../shared/errors.ts";
import type { VersionItem } from "./reads.ts";
import { RestoreButton } from "./RestoreButton.tsx";
import { savedText, useDeleteVersion } from "./versions.ts";
import type { DocumentShown } from "./documents.ts";

export interface VersionRowProps {
  readonly project: string;
  readonly document: DocumentShown;
  readonly version: VersionItem;
  /** The newest version is the document as it is: it is neither restored nor deleted. */
  readonly newest: boolean;
  readonly picked: boolean;
  /** Two versions are picked already and this is not one of them. */
  readonly pickingFull: boolean;
  readonly onPick: (picked: boolean) => void;
}

/** *Delete this version*, after a question that names the version and says it cannot be undone. */
function DeleteVersion({
  project,
  document,
  number,
}: {
  readonly project: string;
  readonly document: DocumentShown;
  readonly number: number;
}) {
  const remove = useDeleteVersion();
  return (
    <>
      <ConfirmDialog
        triggerLabel={t("documents.versions.delete")}
        triggerLook={buttonLook.quiet}
        triggerName={t("documents.versions.delete-named", { number })}
        title={t("documents.versions.delete-title", { number, name: document.name })}
        text={t("documents.versions.delete-text", { number })}
        confirmLabel={t("documents.versions.delete-confirm", { number })}
        cancelLabel={t("common.cancel")}
        confirmLook={buttonLook.danger}
        confirmDisabled={remove.isPending}
        onConfirm={() => {
          remove.mutate({ params: { path: { project, document: document.id, number } } });
        }}
      />
      {remove.isError ? <Alert tone={alertTone.danger}>{messageOf(remove.error)}</Alert> : null}
    </>
  );
}

/** One version in the list: the box that picks it for *Compare*, who and when, its note, and what may be done with it. */
export function VersionRow({
  project,
  document,
  version,
  newest,
  picked,
  pickingFull,
  onPick,
}: VersionRowProps) {
  const number = version.number;
  if (number === undefined || number === null) {
    return null;
  }
  return (
    <li {...partOf(part.documentsVersion)}>
      <Checkbox
        hideLabel
        label={t("documents.versions.pick", { number })}
        isSelected={picked}
        isDisabled={pickingFull && !picked}
        onChange={onPick}
      />
      <div {...partOf(part.filesInfo)}>
        <span {...partOf(part.strong)}>{t("documents.versions.number", { number })}</span>
        <span {...partOf(part.filesMeta)}>{savedText(version)}</span>
        {version.note === undefined || version.note === null ? null : (
          <span {...partOf(part.filesMeta)}>
            {t("documents.versions.note", { note: version.note })}
          </span>
        )}
      </div>
      {newest ? null : (
        <div {...partOf(part.filesActions)}>
          {document.versions.may_new_version ? (
            <RestoreButton project={project} document={document} number={number} />
          ) : null}
          {document.versions.may_delete ? (
            <DeleteVersion project={project} document={document} number={number} />
          ) : null}
        </div>
      )}
    </li>
  );
}
