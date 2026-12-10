import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import {
  Card,
  cardLook,
  Icon,
  iconName,
  iconSize,
  Link,
  partOf,
  part,
  useHoldWhileReading,
  type IconName,
} from "@bugaboo/ui";

import { documentAddress } from "../../shared/document-address.ts";
import { issueAddress } from "../../shared/paths.ts";
import { useRecentlyOpened } from "../../shared/recently-opened.ts";

type Item = Schema<"OpenedItem">;

/** What names an item among the others of the list. */
function keyOf(item: Item): string {
  return [item.kind, item.short_name, item.id].join("/");
}

const issue: Schema<"OpenedKind"> = "issue";
const file: Schema<"EntryKind"> = "file";

/** The icon of what was opened: an issue, a file or a page. */
function iconOf(item: Item): IconName {
  if (item.kind === issue) {
    return iconName.issues;
  }
  return item.document === file ? iconName.file : iconName.page;
}

/** Where the item opens. */
function addressOf(item: Item): string {
  return item.kind === issue
    ? issueAddress(item.id)
    : documentAddress(item.short_name, item.id, item.name);
}

/** The quiet words after the name: the key of an issue, the project of a document. */
function placeOf(item: Item): string {
  return item.kind === issue ? item.id : item.short_name;
}

/**
 * *Recently opened* on the start page (UX §4.1, ADR-0050, decision 6): the last issues and documents the person opened,
 * the newest first, kept for them on the server so the list is the same on every device. A fixed block above the boxes
 * of the person's dashboard; what they may no longer see is not in the answer at all.
 */
export function RecentlyOpenedBlock() {
  const read = useRecentlyOpened();
  useHoldWhileReading(read.isLoading);
  const items = read.data?.items ?? [];
  return (
    <Card heading={t("home.recent")} look={cardLook.block}>
      {items.length === 0 && read.isSuccess ? (
        <p {...partOf(part.muted)}>{t("home.recent-nothing")}</p>
      ) : (
        <ul {...partOf(part.list)}>
          {items.map((item) => (
            <li key={keyOf(item)} {...partOf(part.recentRow)}>
              <Icon name={iconOf(item)} size={iconSize.small} />
              <Link href={addressOf(item)}>{item.name}</Link>
              <span {...partOf(part.muted)}>{placeOf(item)}</span>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}
