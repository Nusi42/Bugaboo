import { t } from "@bugaboo/messages";
import { Button, buttonLook, iconName, IconButton, SelectField, partOf, part } from "@bugaboo/ui";

import { CompactCell } from "./CompactCell.tsx";
import { mayPick, type Cell } from "./levels.ts";
import { originText } from "./origin-text.ts";

export interface CellControlProps<Level extends string> {
  /** The name of the list of levels for screen readers and voice control: "Cost center for Contributor". */
  readonly label: string;
  /** The name of the field or kind alone, for the button that takes a project's setting away. */
  readonly subjectName: string;
  readonly roleName: string;
  /** The name shows only for screen readers: the table already says what the cell is about. */
  readonly hideLabel: boolean;
  readonly levels: readonly Level[];
  readonly levelName: (level: Level) => string;
  /** The short mark of a level: given, the cell is compact, a mark with the choice behind it (UX §5.2). */
  readonly markName?: ((level: Level) => string) | undefined;
  readonly cell: Cell<Level>;
  /** The highest level the person may set. */
  readonly yours: Level;
  /** The table is the one of a project, which can set its own levels and take them away. */
  readonly inProject: boolean;
  /** The table is the one of an issue type: only a level set for that type can be taken away. */
  readonly typed: boolean;
  /** A level to set, or `null` to take away what the project set. */
  readonly onChange: (level: Level | null) => void;
}

/** *Reset*: a button with an icon in a matrix (a row does not grow), with its word elsewhere. */
function ResetButton({
  label,
  icon,
  onReset,
}: {
  readonly label: string;
  readonly icon: boolean;
  readonly onReset: () => void;
}) {
  return icon ? (
    <IconButton icon={iconName.undo} label={label} onPress={onReset} />
  ) : (
    <Button look={buttonLook.quiet} aria-label={label} onPress={onReset}>
      {t("access.reset")}
    </Button>
  );
}

/** The choice of the level: a list of the levels, or in a compact cell a short mark with the choice behind it. */
function LevelChoice<Level extends string>({
  label,
  hideLabel,
  levels,
  levelName,
  markName,
  cell,
  yours,
  onChange,
}: Pick<
  CellControlProps<Level>,
  "label" | "hideLabel" | "levels" | "levelName" | "markName" | "cell" | "yours" | "onChange"
>) {
  const origin = originText(cell.origin);
  return markName === undefined ? (
    <SelectField
      label={label}
      hideLabel={hideLabel}
      {...(origin === undefined ? {} : { description: origin })}
      choices={levels.map((level) => ({
        value: level,
        label: levelName(level),
        disabled: level !== cell.level && !mayPick(levels, yours, level),
      }))}
      value={cell.level}
      onChange={onChange}
    />
  ) : (
    <CompactCell
      label={label}
      levels={levels}
      levelName={levelName}
      markName={markName}
      cell={cell}
      yours={yours}
      onChange={onChange}
    />
  );
}

/** The level of one role for one field or kind: a list of the levels, where it was set, and *Reset*. */
export function CellControl<Level extends string>({
  label,
  subjectName,
  roleName,
  hideLabel,
  levels,
  levelName,
  markName,
  cell,
  yours,
  inProject,
  typed,
  onChange,
}: CellControlProps<Level>) {
  const origin = originText(cell.origin);
  const resettable = typed
    ? cell.for_type === true &&
      (inProject ? cell.origin.kind === "set-here" : cell.origin.kind === "role-own")
    : inProject && cell.origin.kind === "set-here";
  // In a matrix a cell is one control high whatever it says: where the level comes from is words for screen readers beside the list
  // and a tooltip, and *Reset* is a button with an icon beside the list, so no row grows.
  const resetLabel = t("access.reset-label", { subject: subjectName, role: roleName });
  return (
    <div {...partOf(part.accessCell, { variants: [hideLabel && "inline"] })} title={origin}>
      <LevelChoice
        label={label}
        hideLabel={hideLabel}
        levels={levels}
        levelName={levelName}
        markName={markName}
        cell={cell}
        yours={yours}
        onChange={onChange}
      />
      {resettable ? (
        <ResetButton
          label={resetLabel}
          icon={hideLabel}
          onReset={() => {
            onChange(null);
          }}
        />
      ) : null}
    </div>
  );
}
