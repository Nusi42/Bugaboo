import { t } from "@bugaboo/messages";
import { Button, buttonLook, partOf, part, SaveStatus, useLayout } from "@bugaboo/ui";

import { saveStateOf } from "../../../shared/editing/save-state.ts";
import { saveLabels } from "../../../shared/save-labels.ts";
import type { DocumentShown } from "../documents.ts";
import { useAskToSave } from "./use-ask-to-save.tsx";
import type { PageText } from "./use-page-text.ts";

export interface PageActionsProps {
  readonly item: DocumentShown;
  readonly page: PageText;
}

/**
 * The buttons beside the name of a page (UX §4.8): where its save stands, and *Edit* while it is read, or *Save* and
 * *Cancel* while it is edited. *Save* asks for the *Change note* first. They stand where they stay, so the text under
 * them does not move when the editor opens. On a phone they are in the bar of the page instead (UX §3.3).
 */
export function PageActions({ item, page }: PageActionsProps) {
  const phone = useLayout() === "phone";
  const askToSave = useAskToSave(item, page);
  const { text } = page;
  const kind = text.phase.kind;
  const editing = kind !== "reading";
  const saving = kind === "saving";
  const cannotSave = kind === "held" || kind === "lost";
  if (phone) {
    return null;
  }
  return (
    <div {...partOf(part.documentPageActions)}>
      <SaveStatus state={saveStateOf(text, page.savedAt)} labels={saveLabels(page.savedAt)} />
      {!editing && item.may_change ? (
        <Button onPress={text.open}>{t("documents.edit")}</Button>
      ) : null}
      {editing ? (
        <>
          <Button
            look={buttonLook.primary}
            isPending={saving}
            isDisabled={cannotSave}
            onPress={askToSave}
          >
            {t("common.save")}
          </Button>
          <Button onPress={text.cancel}>{t("common.cancel")}</Button>
        </>
      ) : null}
    </div>
  );
}
