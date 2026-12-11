import { t } from "@bugaboo/messages";
import { Alert, alertTone, Checkbox, FilePicker, partOf, part, TextField } from "@bugaboo/ui";

import { messageOf } from "../../shared/errors.ts";
import { formatSize } from "../../shared/file-size.ts";
import { FormWindow } from "../../shared/FormWindow.tsx";
import { windowForms } from "../../shared/window-forms.ts";
import { useUploadForm, type UploadInto } from "./use-upload-form.ts";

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
 * *Upload new version of "name"* (DOC-02, DOC-07, ATT-05) and *Upload* of a first file into a folder (UX §4.8): a file,
 * an optional *Change note*, and for the holder of the file's lock *Keep it locked*. The server judges the upload: a lock
 * of somebody else, a type it never accepts and a size over the limit are told in the window, in the server's words.
 */
export function UploadWindow({
  project,
  into,
  title,
  onClose,
}: {
  readonly project: string;
  readonly into: UploadInto;
  /** The title of the window, which names the file or the folder. */
  readonly title: string;
  readonly onClose: () => void;
}) {
  const form = useUploadForm(project, into, onClose);
  const { chosen } = form;
  return (
    <FormWindow
      form={windowForms.documentUpload}
      title={title}
      submit={t("documents.upload.submit")}
      onSubmit={form.send}
      onClose={onClose}
    >
      {form.problem === undefined ? null : (
        <Alert tone={alertTone.danger}>{messageOf(form.problem)}</Alert>
      )}
      {form.missing ? (
        <Alert tone={alertTone.danger}>{t("documents.upload.choose-first")}</Alert>
      ) : null}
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
          aria-label={t("files.sending", { name: chosen?.name ?? title })}
          max={chosen?.size ?? 1}
          value={form.sent}
        />
      )}
    </FormWindow>
  );
}
