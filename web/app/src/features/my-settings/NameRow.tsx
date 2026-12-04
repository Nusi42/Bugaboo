import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  InPlaceText,
  keepsRoom,
  SaveStatus,
  partOf,
  part,
  type SaveState,
} from "@bugaboo/ui";
import { useState } from "react";

import { api } from "../../shared/api.ts";
import { messageOf } from "../../shared/errors.ts";
import { undoStore } from "../../shared/optimistic-undo.ts";
import { saveLabels } from "../../shared/save-labels.ts";
import { keepPersonName } from "../../shared/session.ts";

/**
 * A change of the name: the name after it, and the name *Undo* goes back to. None for the change
 * that *Undo* makes, which offers no *Undo* of its own.
 */
interface NameChange {
  readonly name: string;
  readonly before?: string;
}

/**
 * The name, changed in place: it saves at once, says *Saved* beside it, and offers *Undo* like every
 * change that can be taken back (UX R7). *Undo* gives back the name the person had before.
 */
export function NameRow({ name }: { readonly name: string }) {
  const [state, setState] = useState<SaveState>("idle");
  const change = api.query.useMutation("put", "/api/v1/me/name");
  const save = (made: NameChange, settled?: (saved: boolean) => void) => {
    setState("saving");
    change.mutate(
      { body: { name: made.name } },
      {
        onSuccess: (data) => {
          keepPersonName(data.name);
          setState("saved");
          settled?.(true);
          const before = made.before;
          if (before !== undefined && before !== data.name) {
            undoStore.offer({
              message: t("profile.name-changed"),
              undo: () => {
                save({ name: before });
              },
            });
          }
        },
        onError: () => {
          setState("not-saved");
          settled?.(false);
        },
      },
    );
  };
  return (
    <div {...partOf(part.formSection)}>
      <h2 {...partOf(part.formSectionTitle)}>{t("profile.name")}</h2>
      <InPlaceText
        label={t("profile.name")}
        buttonLabel={(shown) => t("profile.change-name", { name: shown })}
        value={name}
        required
        onSave={(next, settled) => {
          save({ name: next, before: name }, settled);
        }}
      />
      <div {...partOf(part.row)}>
        <SaveStatus state={state} labels={saveLabels()} variant={keepsRoom} />
      </div>
      {change.isError ? <Alert tone={alertTone.danger}>{messageOf(change.error)}</Alert> : null}
    </div>
  );
}
