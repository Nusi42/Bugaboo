import { t } from "@bugaboo/messages";
import {
  Card,
  cardLook,
  Icon,
  iconSize,
  Link,
  partOf,
  part,
  useHoldWhileReading,
} from "@bugaboo/ui";

import { openedLook, useRecentlyOpened } from "../../shared/recently-opened.ts";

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
          {items.map((item) => {
            const look = openedLook(item);
            return (
              <li key={look.key} {...partOf(part.recentRow)}>
                <Icon name={look.icon} size={iconSize.small} />
                <Link href={look.path}>{item.name}</Link>
                <span {...partOf(part.muted)}>{look.place}</span>
              </li>
            );
          })}
        </ul>
      )}
    </Card>
  );
}
