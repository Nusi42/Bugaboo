import { t } from "@bugaboo/messages";
import { partOf, part } from "@bugaboo/ui";

import type { DocumentShown } from "./documents.ts";
import type { Picking } from "./use-picked.ts";
import { VersionRow } from "./VersionRow.tsx";
import type { VersionItem } from "./reads.ts";

/** The versions read so far, newest first, each with the box that picks it for *Compare*. */
export function VersionList({
  project,
  document,
  items,
  picking,
}: {
  readonly project: string;
  readonly document: DocumentShown;
  readonly items: readonly VersionItem[];
  readonly picking: Picking;
}) {
  const newest = items[0]?.number;
  return (
    <ul {...partOf(part.list)} aria-label={t("documents.versions.title")}>
      {items.map((version) => (
        <VersionRow
          key={version.id ?? version.number}
          project={project}
          document={document}
          version={version}
          newest={version.number === newest}
          picked={picking.picked.includes(version.number ?? 0)}
          pickingFull={picking.full}
          onPick={(on) => {
            picking.pick(version.number ?? 0, on);
          }}
        />
      ))}
    </ul>
  );
}
