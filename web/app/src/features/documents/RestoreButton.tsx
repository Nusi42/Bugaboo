import { t } from "@bugaboo/messages";
import { Alert, alertTone, Button } from "@bugaboo/ui";
import { useMutation } from "@tanstack/react-query";

import { messageOf } from "../../shared/errors.ts";
import { editedThing } from "../../shared/editing/edited-thing.ts";
import { HeldEditNotice } from "../../shared/editing/HeldEditNotice.tsx";
import { PageBeingEdited, restoreVersion } from "./restore-version.ts";
import { refreshDocuments } from "../../shared/document-keys.ts";
import type { DocumentShown } from "./documents.ts";

/**
 * *Restore* of one older version, which makes a new version from it (nothing is lost). Used in the list of versions, with
 * the words of the row, and in *Compare*, where it names the version it restores.
 */
export function RestoreButton({
  project,
  document,
  number,
  named,
  onRestored,
}: {
  readonly project: string;
  readonly document: DocumentShown;
  readonly number: number;
  /** The button says which version it restores (in *Compare*); in a row of the list the row says it. */
  readonly named?: boolean;
  readonly onRestored?: () => void;
}) {
  const restore = useMutation({
    mutationFn: () => restoreVersion(project, document, number),
    ...(onRestored === undefined ? {} : { onSuccess: onRestored }),
    onSettled: () => {
      void refreshDocuments();
    },
  });
  const label = t("documents.versions.restore-named", { number });
  return (
    <>
      <Button
        isPending={restore.isPending}
        aria-label={label}
        onPress={() => {
          restore.mutate();
        }}
      >
        {named === true ? label : t("documents.versions.restore")}
      </Button>
      {restore.error instanceof PageBeingEdited ? (
        <HeldEditNotice held={restore.error.held} thing={editedThing.page} />
      ) : restore.isError ? (
        <Alert tone={alertTone.danger}>{messageOf(restore.error)}</Alert>
      ) : null}
    </>
  );
}
