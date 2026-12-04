import { t } from "@bugaboo/messages";
import { ActionOverlay, Button, buttonLook, partOf, part } from "@bugaboo/ui";

import { mayPick, type Cell } from "./levels.ts";
import { originText } from "./origin-text.ts";

export interface CompactCellProps<Level extends string> {
  /** The field or kind and the role: "Cost center for Contributor". */
  readonly label: string;
  readonly levels: readonly Level[];
  /** What a level is called in full: *Can see*. */
  readonly levelName: (level: Level) => string;
  /** The short mark of a level in the cell: *See*. */
  readonly markName: (level: Level) => string;
  readonly cell: Cell<Level>;
  /** The highest level the person may set. */
  readonly yours: Level;
  readonly onChange: (level: Level) => void;
}

/**
 * The level of one role for one field or kind in a matrix that has little room (UX §5.2): a short mark, with the
 * choice of the levels behind it. Its name says the field, the role and the level in full, and where the level comes
 * from, so a screen reader hears the whole meaning.
 */
export function CompactCell<Level extends string>({
  label,
  levels,
  levelName,
  markName,
  cell,
  yours,
  onChange,
}: CompactCellProps<Level>) {
  const origin = originText(cell.origin);
  const inFull = levelName(cell.level);
  const name =
    origin === undefined
      ? t("access.compact-cell", { cell: label, level: inFull })
      : t("access.compact-cell-from", { cell: label, level: inFull, origin });
  // The mark is for the eye; the words in full are for a screen reader, so it hears the field, the role and the level.
  const words = (
    <>
      <span aria-hidden>{markName(cell.level)}</span>
      <span {...partOf(part.visuallyHidden)}>{name}</span>
    </>
  );
  const choices = levels
    .filter((level) => level !== cell.level && mayPick(levels, yours, level))
    .map((level) => ({
      id: level,
      label: levelName(level),
      onAction: () => {
        onChange(level);
      },
    }));
  return choices.length === 0 ? (
    <span {...partOf(part.accessMark)}>{words}</span>
  ) : (
    <ActionOverlay
      label={name}
      actions={choices}
      cancelLabel={t("common.cancel")}
      renderTrigger={(onOpen) => (
        <Button look={buttonLook.quiet} {...(onOpen === undefined ? {} : { onPress: onOpen })}>
          {words}
        </Button>
      )}
    />
  );
}
