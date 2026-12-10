import { t } from "@bugaboo/messages";
import { Alert, alertTone, Button, partOf, part, ShowMoreOf, DelayedSkeleton } from "@bugaboo/ui";
import { useState } from "react";

import { messageOf } from "../../shared/errors.ts";
import { itemsOf } from "../../shared/paged.ts";
import { CompareWindow } from "./CompareWindow.tsx";
import { useVersions, type DocumentShown } from "./documents.ts";
import { usePickedVersions, usePrefetchedComparison } from "./use-picked.ts";
import { VersionList } from "./VersionList.tsx";

/** *Compare* with the hint that says how many versions it needs; the button keeps its place whether it is on or off. */
function CompareBar({
  pair,
  onCompare,
}: {
  readonly pair: readonly [number, number] | undefined;
  readonly onCompare: () => void;
}) {
  return (
    <div {...partOf(part.row)}>
      <Button isDisabled={pair === undefined} onPress={onCompare}>
        {t("documents.versions.compare")}
      </Button>
      <span {...partOf(part.muted)}>{t("documents.versions.compare-hint")}</span>
    </div>
  );
}

/**
 * The versions of a page or a file, newest first (DOC-02, M11-Q8): each with who, when and its *Change note*, a box to
 * pick it, *Compare* for two picked ones, *Restore* and *Delete this version* where the server says the reader may. It is
 * the *Versions* part of the side of the section, which gives it its heading; it keeps its place while the list loads and
 * while a window opens over the page.
 */
export function VersionsPanel({
  project,
  document,
}: {
  readonly project: string;
  readonly document: DocumentShown;
}) {
  const versions = useVersions(document);
  const items = itemsOf(versions.data?.pages);
  const picking = usePickedVersions(items.flatMap((version) => version.number ?? []));
  // Read as soon as two are picked, so the window opens with what it shows and nothing flashes.
  usePrefetchedComparison(project, document.id, picking.pair);
  const [comparing, setComparing] = useState(false);
  return (
    <div {...partOf(part.stack)}>
      {versions.isError ? <Alert tone={alertTone.danger}>{messageOf(versions.error)}</Alert> : null}
      {versions.isPending ? <DelayedSkeleton /> : null}
      <CompareBar
        pair={picking.pair}
        onCompare={() => {
          setComparing(true);
        }}
      />
      <VersionList project={project} document={document} items={items} picking={picking} />
      <ShowMoreOf label={t("documents.versions.show-more")} list={versions} />
      {comparing && picking.pair !== undefined ? (
        <CompareWindow
          project={project}
          document={document}
          versions={picking.pair}
          onClose={() => {
            setComparing(false);
          }}
        />
      ) : null}
    </div>
  );
}
