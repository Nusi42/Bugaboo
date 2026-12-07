import { t } from "@bugaboo/messages";
import { Alert, alertTone, TextField } from "@bugaboo/ui";
import { useState } from "react";

import { FormWindow } from "../../../shared/FormWindow.tsx";
import { windowForms } from "../../../shared/window-forms.ts";
import { useSending } from "./sending.ts";

export interface NameWindowProps {
  readonly title: string;
  /** The words of the button that does it: *Make folder*, *Rename*. */
  readonly submit: string;
  /** The name the box starts with. */
  readonly name: string;
  /** Sends the name; the window closes when the server took it. */
  readonly onName: (name: string) => Promise<void>;
  readonly onClose: () => void;
}

/**
 * A window that asks for one name (UX §4.8): *New folder* and *Rename*. The server says when the folder holds the name
 * already; the window then stays open with its words.
 */
export function NameWindow({ title, submit, name, onName, onClose }: NameWindowProps) {
  const [value, setValue] = useState(name);
  const sending = useSending(() => onName(value.trim()), onClose);
  return (
    <FormWindow
      form={windowForms.documentName}
      title={title}
      submit={submit}
      onSubmit={sending.send}
      onClose={onClose}
    >
      <TextField label={t("documents.name")} value={value} onChange={setValue} />
      {sending.problem === undefined ? null : (
        <Alert tone={alertTone.danger}>{sending.problem}</Alert>
      )}
    </FormWindow>
  );
}
