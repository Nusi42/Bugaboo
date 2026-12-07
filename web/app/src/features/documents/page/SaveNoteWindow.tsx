import { t } from "@bugaboo/messages";
import { TextField } from "@bugaboo/ui";
import { useState } from "react";

import { FormWindow } from "../../../shared/FormWindow.tsx";
import { windowForms } from "../../../shared/window-forms.ts";

export interface SaveNoteWindowProps {
  readonly name: string;
  /** Saves the page with the note; an empty note is no note. */
  readonly onSave: (note: string) => void;
  readonly onClose: () => void;
}

/** *Save* of a page (UX §4.8): it asks for an optional *Change note*, which the new version keeps. */
export function SaveNoteWindow({ name, onSave, onClose }: SaveNoteWindowProps) {
  const [note, setNote] = useState("");
  return (
    <FormWindow
      form={windowForms.savePage}
      title={t("documents.save-title", { name })}
      submit={t("common.save")}
      onSubmit={() => {
        onSave(note);
        onClose();
      }}
      onClose={onClose}
    >
      <TextField
        label={t("documents.change-note")}
        description={t("documents.change-note-hint")}
        value={note}
        onChange={setNote}
      />
    </FormWindow>
  );
}
