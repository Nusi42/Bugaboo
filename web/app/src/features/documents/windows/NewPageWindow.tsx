import { t } from "@bugaboo/messages";
import { Alert, alertTone, ChoiceGroup, choiceGroupLook, TextField } from "@bugaboo/ui";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";

import { documentAddress } from "../../../shared/document-address.ts";
import { FormWindow } from "../../../shared/FormWindow.tsx";
import { windowForms } from "../../../shared/window-forms.ts";
import { createDocument, entryKind } from "../documents.ts";
import { useReadyMadePages } from "../ready-made.ts";
import { useSending } from "./sending.ts";

/** The choice of *Start from* that is no ready-made page. */
const EMPTY = "";

export interface NewPageWindowProps {
  readonly project: string;
  /** The folder the page goes into, with its name; none at the top. */
  readonly folder: { readonly id: string; readonly name: string } | null;
  readonly onClose: () => void;
}

/**
 * *New page* (UX §4.8, DOC-06): its name first, then what it starts from, *Empty page* or one of the organization's
 * ready-made pages. The new page is a copy, and it opens once it is made.
 */
export function NewPageWindow({ project, folder, onClose }: NewPageWindowProps) {
  const [name, setName] = useState("");
  const [from, setFrom] = useState(EMPTY);
  const readyMade = useReadyMadePages();
  const navigate = useNavigate();
  const sending = useSending(async () => {
    const made = await createDocument(project, {
      kind: entryKind.page,
      name: name.trim(),
      folder: folder?.id ?? null,
      ready_made: from === EMPTY ? null : from,
    });
    await navigate({ href: documentAddress(project, made.id, made.name) });
  }, onClose);
  return (
    <FormWindow
      form={windowForms.newPage}
      title={
        folder === null
          ? t("documents.new-page-title")
          : t("documents.new-page-in", { folder: folder.name })
      }
      submit={t("documents.create-page")}
      onSubmit={sending.send}
      onClose={onClose}
    >
      <TextField label={t("documents.name")} value={name} onChange={setName} />
      <ChoiceGroup
        legend={t("documents.start-from")}
        look={choiceGroupLook.radios}
        value={from}
        onChange={setFrom}
        choices={[
          { value: EMPTY, label: t("documents.empty-page") },
          ...(readyMade.data ?? []).map((page) => ({ value: page.id, label: page.name })),
        ]}
      />
      <p>{t("documents.copy-note")}</p>
      {sending.problem === undefined ? null : (
        <Alert tone={alertTone.danger}>{sending.problem}</Alert>
      )}
    </FormWindow>
  );
}
