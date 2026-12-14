import { t } from "@bugaboo/messages";
import {
  Icon,
  iconName,
  iconSize,
  partOf,
  part,
  ReadingHold,
  useHoldWhileReading,
  useLayout,
} from "@bugaboo/ui";
import type { ReactNode } from "react";

import { formatAgo } from "../../shared/format.ts";
import { itemsOf } from "../../shared/paged.ts";
import { personName } from "../../shared/person.ts";
import { useNow } from "../../shared/use-now.ts";
import { WrittenBy } from "../../shared/WrittenBy.tsx";
import { entryKind, useFolderPath, useVersions, type DocumentShown } from "./documents.ts";
import { ReachDocument } from "./reach.tsx";

export interface DocumentHeadProps {
  readonly item: DocumentShown;
  /** What stands at the end of the line of the name: *Edit*, *Save*, where the save stands. */
  readonly actions?: ReactNode;
  /** Whether *Pin to sidebar* stands in the head. */
  readonly pinnable?: boolean;
}

/**
 * Who changed the document last and when, with the number of its newest version where it has versions, and whether
 * the versions are still on their way.
 */
function useChangedLine(item: DocumentShown): { readonly line: string; readonly reading: boolean } {
  const now = useNow();
  const versions = useVersions(item, item.kind !== entryKind.folder);
  const newest = itemsOf(versions.data?.pages)[0]?.number;
  const who = personName(item.changed_by);
  const when = formatAgo(item.changed_at, now);
  const line =
    newest === undefined || newest === null
      ? t("documents.changed-line", { who, when })
      : t("documents.version-line", { number: String(newest), who, when });
  return { line, reading: versions.isLoading };
}

/**
 * The line over the name: the folders the document is in, then its newest version and who changed it and when. It
 * waits in the hold of the head until the folders and the versions have come, so its words never move once seen
 * (UX §6.4).
 */
function HeadLine({ item }: { readonly item: DocumentShown }) {
  const path = useFolderPath(item.project.short_name, item);
  const changed = useChangedLine(item);
  useHoldWhileReading(path.isLoading || changed.reading);
  return (
    <p {...partOf(part.documentHeadLine)}>
      {(path.data ?? []).map((step) => (
        <span key={step.id} {...partOf(part.documentHeadStep)}>
          {step.name}
          <Icon name={iconName.next} size={iconSize.small} />
        </span>
      ))}
      <span>{changed.line}</span>
    </p>
  );
}

/**
 * The head of an open folder, page or file (UX §4.8): the folders it is in, the newest version and who changed it
 * and when, then its name as the heading of the page. The line keeps its height while it is read, so nothing under it
 * moves. On a phone the name stands in the bar of the app, so the heading is for screen readers only.
 */
export function DocumentHead({ item, actions, pinnable = true }: DocumentHeadProps) {
  const phone = useLayout() === "phone";
  return (
    <header {...partOf(part.documentHead)}>
      <ReadingHold>
        <HeadLine item={item} />
      </ReadingHold>
      {/* A page made with AI says so on a line of its own, wherever it is read (COMP-08), as a description and a
          comment do; the line above ends in an ellipsis and would cut it. */}
      <WrittenBy mark={item.written_by} />
      <div {...partOf(part.documentHeadTitle)}>
        <h1 {...partOf(part.documentHeadName, { variants: [phone && "phone"] })}>{item.name}</h1>
        {/* *Pin to sidebar* stands before the actions: when they change (*Edit* turns into *Save*), it stays put. */}
        {pinnable ? <ReachDocument item={item} /> : null}
        {actions}
      </div>
    </header>
  );
}
