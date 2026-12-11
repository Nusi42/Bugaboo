import { t } from "@bugaboo/messages";

import {
  calendarDayOf,
  daysUntil,
  formatDateTime,
  formatTime,
  weekdayName,
} from "../../shared/format.ts";
import { personNameInside } from "../../shared/person.ts";
import type { FileLock } from "./reads.ts";

/** How many days back a moment is still said by its weekday (*Mon 10:12*); earlier ones are said with their date. */
const WEEKDAY_DAYS = 6;

/** A moment short, as the badge says it: *Mon 10:12* within the week, with its date before. */
function shortMoment(moment: string): string {
  const days = daysUntil(moment, Date.now());
  if (days > 0 || days < -WEEKDAY_DAYS) {
    return formatDateTime(moment);
  }
  return t("documents.lock.moment", {
    weekday: weekdayName(calendarDayOf(new Date(moment).getTime()), "short"),
    time: formatTime(moment),
  });
}

/**
 * Who holds the lock and since when: the words of the badge on a file and in the tree, for screen readers too. The one
 * place that says it.
 */
export function badgeText(lock: Pick<FileLock, "mine" | "holder" | "since">): string {
  const since = shortMoment(lock.since);
  return lock.mine
    ? t("documents.lock.badge-mine", { since })
    : t("documents.lock.badge", { name: personNameInside(lock.holder), since });
}
