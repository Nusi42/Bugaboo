import { editedThing } from "../../shared/editing/edited-thing.ts";
import { ChangedAfterNote, LongTextNotices } from "../../shared/editing/LongTextNotices.tsx";
import type { Description } from "./use-description.ts";
import { useWhoChanged } from "./use-who-changed.ts";

export interface DescriptionEditNoticesProps {
  readonly description: Description;
  /** The ID of the issue and the part of it, to find out who changed the text. */
  readonly issue: string;
  readonly which: string;
  /** Whether *Compare and save* or *Show changes* is open. */
  readonly comparing: boolean;
  readonly onCompare: () => void;
}

/** The text changed after the person started: who changed it, as the history of the issue tells. */
function ChangedAfter({
  issue,
  which,
  version,
  onCompare,
}: Pick<DescriptionEditNoticesProps, "issue" | "which" | "onCompare"> & {
  readonly version: number;
}) {
  const name = useWhoChanged(issue, which, version);
  return <ChangedAfterNote name={name} onCompare={onCompare} />;
}

/** What the person needs to know while they edit a long text of an issue: the notes of every long text. */
export function DescriptionEditNotices(props: DescriptionEditNoticesProps) {
  const { description, comparing, onCompare } = props;
  return (
    <LongTextNotices
      text={description}
      thing={editedThing.description}
      comparing={comparing}
      onCompare={onCompare}
      changedAfter={
        <ChangedAfter
          issue={props.issue}
          which={props.which}
          version={description.version}
          onCompare={onCompare}
        />
      }
    />
  );
}
