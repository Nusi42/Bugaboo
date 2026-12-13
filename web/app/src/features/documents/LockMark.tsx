import { Icon, iconName, iconSize, partOf, part } from "@bugaboo/ui";
import { t } from "@bugaboo/messages";

import { personNameInside } from "../../shared/person.ts";
import type { EntryLock } from "./documents.ts";
import { badgeText } from "./lock-badge.ts";

/**
 * The badge of a file that is locked for editing, in the tree (UX §4.8): a small pen with the name of who holds the lock,
 * written out because a phone has no pointer to hover; the lock the viewer holds is marked in the accent and says *You*.
 * The title and the words for screen readers are those of the badge on the file.
 */
export function LockMark({ lock }: { readonly lock: EntryLock }) {
  const text = badgeText(lock);
  return (
    <span {...partOf(part.documentLockMark, { variants: [lock.mine && "mine"] })} title={text}>
      <Icon name={iconName.edit} size={iconSize.small} />
      <span aria-hidden>
        {lock.mine ? t("documents.lock.mark-mine") : personNameInside(lock.holder)}
      </span>
      <span {...partOf(part.visuallyHidden)}>{text}</span>
    </span>
  );
}
