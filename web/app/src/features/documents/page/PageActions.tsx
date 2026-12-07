import { t } from "@bugaboo/messages";
import { Button, buttonLook, partOf, part, SaveStatus, useLayout } from "@bugaboo/ui";

import { saveStateOf } from "../../../shared/editing/save-state.ts";
import { saveLabels } from "../../../shared/save-labels.ts";
import type { DocumentShown } from "../documents.ts";
import { useSection } from "../section.ts";
import { SaveNoteWindow } from "./SaveNoteWindow.tsx";
import type { PageText } from "./use-page-text.ts";

export interface PageActionsProps {
  readonly item: DocumentShown;
  readonly page: PageText;
}

/**
 * The buttons beside the name of a page (UX §4.8): where its save stands, and *Edit* while it is read, or *Save* and
 * *Cancel* while it is edited. *Save* asks for the *Change note* first. They stand where they stay, so the text under
 * them does not move when the editor opens.
 */
export function PageActions({ item, page }: PageActionsProps) {
  const section = useSection();
  // On a phone *Edit* stands in the bar of the page (UX §3.3).
  const phone = useLayout() === "phone";
  const { text } = page;
  const kind = text.phase.kind;
  const editing = kind !== "reading";
  const saving = kind === "saving";
  const cannotSave = kind === "held" || kind === "lost";
  return (
    <div {...partOf(part.documentPageActions)}>
      <SaveStatus state={saveStateOf(text, page.savedAt)} labels={saveLabels(page.savedAt)} />
      {!editing && item.may_change && !phone ? (
        <Button onPress={text.open}>{t("documents.edit")}</Button>
      ) : null}
      {editing ? (
        <>
          <Button
            look={buttonLook.primary}
            isPending={saving}
            isDisabled={cannotSave}
            onPress={() => {
              section.show((close) => (
                <SaveNoteWindow name={item.name} onSave={page.saveWithNote} onClose={close} />
              ));
            }}
          >
            {t("common.save")}
          </Button>
          <Button onPress={text.cancel}>{t("common.cancel")}</Button>
        </>
      ) : null}
    </div>
  );
}
