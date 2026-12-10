import { t } from "@bugaboo/messages";
import { Alert, alertTone, Button, partOf, part } from "@bugaboo/ui";
import type { ReactNode } from "react";

import { messageOf } from "../../shared/errors.ts";
import { personName } from "../../shared/person.ts";
import type { EditedThing } from "../../shared/editing/edited-thing.ts";
import { HeldEditNotice } from "../../shared/editing/HeldEditNotice.tsx";
import { LostEditNotice } from "../../shared/editing/LostEditNotice.tsx";
import { OfferedDraft } from "./OfferedDraft.tsx";
import type { LongText } from "../../shared/editing/use-long-text.ts";

export interface LongTextNoticesProps {
  readonly text: LongText;
  /** What is being edited, as the notes name it: *the description*, *this page*. */
  readonly thing: EditedThing;
  /** Whether *Compare and save* or *Show changes* is open. */
  readonly comparing: boolean;
  readonly onCompare: () => void;
  /** The note that the text changed after the person started (`ChangedAfterNote`), drawn while that is so. */
  readonly changedAfter: ReactNode;
}

/** The text changed after the person started: who changed it, if the screen can tell, and the way to see the changes. */
export function ChangedAfterNote({
  name,
  onCompare,
}: {
  readonly name: string | undefined;
  readonly onCompare: () => void;
}) {
  return (
    <Alert tone={alertTone.info}>
      <div {...partOf(part.issueNote)}>
        <span>
          {name === undefined
            ? t("issues.changed-after-you")
            : t("issues.changed-after-you-by", { name })}
        </span>
        <Button onPress={onCompare}>{t("issues.show-changes")}</Button>
      </div>
    </Alert>
  );
}

/**
 * What the person needs to know while they edit a long text (ISS-17, ADR-0019), the description of an issue as a page
 * of the documents: a draft, somebody else editing, a request to finish, a change after they started, a lost lock, a
 * failure. One set of notes for every long text, so each says the same.
 */
export function LongTextNotices({
  text,
  thing,
  comparing,
  onCompare,
  changedAfter,
}: LongTextNoticesProps) {
  const { asked, phase, saved, startedFrom, problem } = text;
  const changed = saved !== startedFrom && phase.kind !== "lost" && phase.kind !== "reading";
  return (
    <>
      <OfferedDraft text={text} thing={thing} />
      {phase.kind === "held" ? (
        <HeldEditNotice
          held={phase.lock}
          thing={thing}
          onAskToFinish={text.askToFinish}
          onEditAnyway={text.editAnyway}
        />
      ) : null}
      {asked === null ? null : (
        <Alert tone={alertTone.warning}>
          <div {...partOf(part.issueNote)}>
            <span>{t("issues.asked-to-finish", { name: personName(asked) })}</span>
            <Button onPress={text.save}>{t("common.save")}</Button>
          </div>
        </Alert>
      )}
      {changed && !comparing ? changedAfter : null}
      {phase.kind === "lost" ? (
        <LostEditNotice reason={phase.reason} by={phase.by} thing={thing}>
          <Button onPress={onCompare}>{t("issues.compare-and-save")}</Button>
        </LostEditNotice>
      ) : null}
      {problem === null || problem === undefined ? null : (
        <Alert tone={alertTone.danger}>{messageOf(problem)}</Alert>
      )}
    </>
  );
}
