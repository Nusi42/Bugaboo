import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { Button, buttonLook, ItemActions, partOf, part, SaveStatus } from "@bugaboo/ui";

import { editedThing } from "../../../shared/editing/edited-thing.ts";
import { ChangedAfterNote, LongTextNotices, useComparing } from "../../long-text/index.ts";
import { saveStateOf } from "../../../shared/editing/save-state.ts";
import { saveLabels } from "../../../shared/save-labels.ts";
import { EditorInPlace } from "./EditorInPlace.tsx";
import { useReadyMadeText } from "./use-ready-made-text.ts";

export interface ReadyMadeEditorProps {
  readonly page: Schema<"ReadyMadePageItem">;
  /** Back to the list of ready-made pages, after *Cancel*. */
  readonly onDone: () => void;
  /** *Delete* in the editor's *More*, with *Undo*. */
  readonly onDelete: () => void;
}

/**
 * The editor of a ready-made page (DOC-06, UX §4.8): the editor of a page, under its edit lock, with the notes of every
 * long text, *Save*, *Cancel*, and *Delete* in its *More*. A page created from it earlier does not change.
 */
export function ReadyMadeEditor({ page, onDone, onDelete }: ReadyMadeEditorProps) {
  const { text, savedAt } = useReadyMadeText(page);
  const compare = useComparing(text);
  const kind = text.phase.kind;
  const saving = kind === "saving";
  const cannotSave = kind === "held" || kind === "lost";
  // The editor opens again after a save, untouched until the next change: the save stands as *Saved*.
  const saveState = kind === "open" && savedAt !== null ? "saved" : saveStateOf(text, savedAt);
  return (
    <div {...partOf(part.stack)}>
      <div {...partOf(part.documentPageActions)}>
        <SaveStatus state={saveState} labels={saveLabels(savedAt)} />
        <Button
          look={buttonLook.primary}
          isPending={saving}
          isDisabled={cannotSave}
          onPress={text.save}
        >
          {t("common.save")}
        </Button>
        <Button
          onPress={() => {
            text.cancel();
            onDone();
          }}
        >
          {t("common.cancel")}
        </Button>
        <ItemActions
          label={t("documents.more-of", { name: page.name })}
          cancelLabel={t("common.cancel")}
          actions={[{ id: "delete", label: t("documents.ready-made.delete"), onAction: onDelete }]}
        />
      </div>
      <LongTextNotices
        text={text}
        thing={editedThing.page}
        comparing={compare.shown}
        onCompare={compare.open}
        changedAfter={<ChangedAfterNote name={undefined} onCompare={compare.open} />}
      />
      {compare.panel}
      {/* The editor keeps its place while somebody else edits, so nothing moves when they finish. */}
      <div {...partOf(part.documentPageBody)}>
        <EditorInPlace name={page.name} text={text} fallback={null} />
      </div>
    </div>
  );
}
