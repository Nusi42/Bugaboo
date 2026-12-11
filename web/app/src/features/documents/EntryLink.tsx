import { ariaCurrent, Icon, iconSize, partOf, part } from "@bugaboo/ui";
import { Link } from "react-aria-components";

import { documentAddress } from "../../shared/document-address.ts";
import { entryIcon, type Entry } from "./documents.ts";
import { LockMark } from "./LockMark.tsx";
import { RestrictedMark } from "./RestrictedMark.tsx";
import { useSection } from "./section.ts";

/** The link of a row of the tree: its icon and name, and, for the people who see it, the quiet mark of a restricted one. */
export function EntryLink({ entry }: { readonly entry: Entry }) {
  const section = useSection();
  return (
    <>
      <Link
        {...partOf(part.documentTreeLink)}
        href={documentAddress(section.project, entry.id, entry.name)}
        {...(section.current === entry.id ? { "aria-current": ariaCurrent.page } : {})}
      >
        <Icon name={entryIcon[entry.kind]} size={iconSize.small} />
        <span {...partOf(part.wrap)}>{entry.name}</span>
      </Link>
      {entry.restricted ? <RestrictedMark /> : null}
      {entry.lock === undefined || entry.lock === null ? null : <LockMark lock={entry.lock} />}
    </>
  );
}
