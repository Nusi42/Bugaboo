import { t } from "@bugaboo/messages";
import { Icon, iconName, iconSize, partOf, part, useLayout } from "@bugaboo/ui";
import type { ReactNode } from "react";

import { formatAgo } from "../../shared/format.ts";
import { itemsOf } from "../../shared/paged.ts";
import { personName } from "../../shared/person.ts";
import { useNow } from "../../shared/use-now.ts";
import { entryKind, useFolderPath, useVersions, type DocumentShown } from "./documents.ts";
import { ReachDocument } from "./reach.tsx";

export interface DocumentHeadProps {
  readonly item: DocumentShown;
  /** What stands at the end of the line of the name: *Edit*, *Save*, where the save stands. */
  readonly actions?: ReactNode;
}

/** Who changed the document last and when, with the number of its newest version where it has versions. */
function useChangedLine(item: DocumentShown): string {
  const now = useNow();
  const versions = useVersions(item, item.kind !== entryKind.folder);
  const newest = itemsOf(versions.data?.pages)[0]?.number;
  const who = personName(item.changed_by);
  const when = formatAgo(item.changed_at, now);
  return newest === undefined || newest === null
    ? t("documents.changed-line", { who, when })
    : t("documents.version-line", { number: String(newest), who, when });
}

/**
 * The head of an open folder, page or file (UX §4.8): the folders it is in, the newest version and who changed it
 * and when, then its name as the heading of the page. The line keeps its height while it is read, so nothing under it
 * moves. On a phone the name stands in the bar of the app, so the heading is for screen readers only.
 */
export function DocumentHead({ item, actions }: DocumentHeadProps) {
  const path = useFolderPath(item.project.short_name, item);
  const phone = useLayout() === "phone";
  const line = useChangedLine(item);
  return (
    <header {...partOf(part.documentHead)}>
      <p {...partOf(part.documentHeadLine)}>
        {(path.data ?? []).map((step) => (
          <span key={step.id} {...partOf(part.documentHeadStep)}>
            {step.name}
            <Icon name={iconName.next} size={iconSize.small} />
          </span>
        ))}
        <span>{line}</span>
      </p>
      <div {...partOf(part.documentHeadTitle)}>
        <h1 {...partOf(part.documentHeadName, { variants: [phone && "phone"] })}>{item.name}</h1>
        {/* *Pin to sidebar* stands before the actions: when they change (*Edit* turns into *Save*), it stays put. */}
        <ReachDocument item={item} />
        {actions}
      </div>
    </header>
  );
}
