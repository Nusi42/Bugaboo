import { Icon, iconName, iconSize, partOf, part } from "@bugaboo/ui";

import type { EntryLock } from "./documents.ts";
import { badgeText } from "./lock-badge.ts";

/**
 * The badge of a file that is locked for editing, in the tree (UX §4.8): a small pen, with who holds the lock and since
 * when for the pointer and for screen readers, in the same words as the badge on the file.
 */
export function LockMark({ lock }: { readonly lock: EntryLock }) {
  const text = badgeText(lock);
  return (
    <span {...partOf(part.muted)} title={text}>
      <Icon name={iconName.edit} size={iconSize.small} />
      <span {...partOf(part.visuallyHidden)}>{text}</span>
    </span>
  );
}
