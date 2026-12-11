import { t } from "@bugaboo/messages";
import { Button, buttonLook, partOf, part, useLayout } from "@bugaboo/ui";

import type { DocumentShown } from "./documents.ts";
import { RestoreButton } from "./RestoreButton.tsx";

/**
 * The buttons of the window *Compare*: *Close* where the head of the window has none (a phone), then *Restore* of the older
 * version, as the other windows put the way out before the action. A computer closes the window from its head.
 */
export function CompareFooter({
  project,
  document,
  older,
  loaded,
  onClose,
}: {
  readonly project: string;
  readonly document: DocumentShown;
  readonly older: number;
  /** Both versions are read: only then there is something to restore from. */
  readonly loaded: boolean;
  readonly onClose: () => void;
}) {
  const phone = useLayout() === "phone";
  return (
    <div {...partOf(part.windowFooterActions)}>
      {phone ? (
        <Button look={buttonLook.quiet} onPress={onClose}>
          {t("common.close")}
        </Button>
      ) : null}
      {loaded && document.versions.may_new_version ? (
        <RestoreButton
          named
          project={project}
          document={document}
          number={older}
          onRestored={onClose}
        />
      ) : null}
    </div>
  );
}
