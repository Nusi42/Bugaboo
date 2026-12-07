import { t } from "@bugaboo/messages";
import { Alert, alertTone, Checkbox, FilePicker, partOf, part, TextField } from "@bugaboo/ui";

import { messageOf } from "../../shared/errors.ts";
import { formatSize } from "../../shared/file-size.ts";
import { FormWindow } from "../../shared/FormWindow.tsx";
import { windowForms } from "../../shared/window-forms.ts";
import type { DocumentShown } from "./documents.ts";
import { useUploadForm } from "./use-upload-form.ts";

/** The button that chooses the file, and which file is chosen. */
function ChosenFile({
  chosen,
  onChoose,
}: {
  readonly chosen: File | undefined;
  readonly onChoose: (file: File | undefined) => void;
}) {
  return (
    <div {...partOf(part.row)}>
      <FilePicker
        chooseLabel={t("documents.upload.choose")}
        onFiles={(files) => {
          onChoose(files[0]);
        }}
      />
      <span {...partOf(part.muted)}>
        {chosen === undefined
          ? t("documents.upload.nothing-chosen")
          : t("documents.upload.chosen", { name: chosen.name, size: formatSize(chosen.size) })}
      </span>
    </div>
  );
}

/**
 * *Upload new version of "name"* (DOC-02, DOC-07, ATT-05): a file, an optional *Change note*, and for the holder of the
 * file's lock *Keep it locked*. The new version is the server's to judge: a lock of somebody else, a type it never
 * accepts and a size over the limit are told in the window, in the server's words.
 */
export function UploadWindow({
  project,
  file,
  onClose,
}: {
  readonly project: string;
  readonly file: DocumentShown;
  readonly onClose: () => void;
}) {
  const form = useUploadForm(project, file, onClose);
  const { chosen } = form;
  return (
    <FormWindow
      form={windowForms.documentUpload}
      title={t("documents.upload.title", { name: file.name })}
      submit={t("documents.upload.submit")}
      onSubmit={form.send}
      onClose={onClose}
    >
      {form.problem === undefined ? null : (
        <Alert tone={alertTone.danger}>{messageOf(form.problem)}</Alert>
      )}
      <ChosenFile chosen={chosen} onChoose={form.setChosen} />
      <TextField label={t("documents.change-note")} value={form.note} onChange={form.setNote} />
      {form.holds ? (
        <Checkbox
          label={t("documents.lock.keep-locked")}
          isSelected={form.keepLocked}
          onChange={form.setKeepLocked}
        />
      ) : null}
      {form.sent === undefined ? null : (
        <progress
          {...partOf(part.filesProgress)}
          aria-label={t("files.sending", { name: chosen?.name ?? file.name })}
          max={chosen?.size ?? 1}
          value={form.sent}
        />
      )}
    </FormWindow>
  );
}
