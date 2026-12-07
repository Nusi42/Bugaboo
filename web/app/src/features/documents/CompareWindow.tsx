import { t } from "@bugaboo/messages";
import { Alert, alertTone, Button, buttonLook, partOf, part, Window } from "@bugaboo/ui";
import { useQuery } from "@tanstack/react-query";

import { messageOf } from "../../shared/errors.ts";
import { useWindowProps } from "../../shared/use-window-props.ts";
import { windowForms } from "../../shared/window-forms.ts";
import { Sides } from "./CompareSides.tsx";
import type { DocumentShown } from "./documents.ts";
import { compareOptions } from "./reads.ts";
import { RestoreButton } from "./RestoreButton.tsx";

/**
 * *Compare* of two versions of a page or a file (DOC-02, M11-Q8): a window over the page, which does not move what is
 * under it. A page shows its words marked as *Show changes* does, a file shows the two versions side by side. The
 * older version can be restored from here, as a new version.
 */
export function CompareWindow({
  project,
  document,
  versions: [older, newer],
  onClose,
}: {
  readonly project: string;
  readonly document: DocumentShown;
  readonly versions: readonly [number, number];
  readonly onClose: () => void;
}) {
  const compared = useQuery(compareOptions(project, document.id, older, newer));
  return (
    <Window
      {...useWindowProps(windowForms.compareVersions)}
      title={t("documents.compare.title", { older, newer })}
      isOpen
      ready={compared.data !== undefined || compared.isError}
      onOpenChange={(isOpen) => {
        if (!isOpen) {
          onClose();
        }
      }}
      footer={
        <div {...partOf(part.windowFooterActions)}>
          {compared.data !== undefined && document.may_change ? (
            <RestoreButton
              named
              project={project}
              document={document}
              number={older}
              onRestored={onClose}
            />
          ) : null}
          <Button look={buttonLook.quiet} onPress={onClose}>
            {t("common.close")}
          </Button>
        </div>
      }
    >
      {compared.isError ? <Alert tone={alertTone.danger}>{messageOf(compared.error)}</Alert> : null}
      {compared.data === undefined ? null : (
        <Sides from={compared.data.from} to={compared.data.to} />
      )}
    </Window>
  );
}
