import { t } from "@bugaboo/messages";
import { Alert, alertTone, Window } from "@bugaboo/ui";

import { messageOf } from "../../shared/errors.ts";
import { useWindowProps } from "../../shared/use-window-props.ts";
import { windowForms } from "../../shared/window-forms.ts";
import { CompareFooter } from "./CompareFooter.tsx";
import { Sides } from "./CompareSides.tsx";
import type { DocumentShown } from "./documents.ts";
import { useCompared } from "./use-compared.ts";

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
  const { compared, words, ready } = useCompared(project, document.id, older, newer);
  return (
    <Window
      {...useWindowProps(windowForms.compareVersions)}
      title={t("documents.compare.title", { older, newer })}
      isOpen
      ready={ready}
      onOpenChange={(isOpen) => {
        if (!isOpen) {
          onClose();
        }
      }}
      footer={
        <CompareFooter
          project={project}
          document={document}
          older={older}
          loaded={compared.data !== undefined}
          onClose={onClose}
        />
      }
    >
      {compared.isError ? <Alert tone={alertTone.danger}>{messageOf(compared.error)}</Alert> : null}
      {compared.data === undefined ? null : (
        <Sides from={compared.data.from} to={compared.data.to} words={words} />
      )}
    </Window>
  );
}
