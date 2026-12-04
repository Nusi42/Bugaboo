import { useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { Group } from "react-aria-components";

import { partOf } from "./parts.ts";
import { choiceGroupLook, type ChoiceGroupLook } from "./props.ts";
import { part } from "./tokens.ts";

/** Words of the HTML standard, not text for people. */
const radio = "radio";

export interface Choice<Value extends string> {
  readonly value: Value;
  /** The visible name of the choice, already in the person's language. */
  readonly label: string;
  /** The choice takes something away: it is drawn in the color of warnings once it is chosen. */
  readonly danger?: boolean;
}

export interface ChoiceGroupProps<Value extends string> {
  /** The visible name of the group, already in the person's language. */
  readonly legend: string;
  readonly choices: readonly Choice<Value>[];
  /** The chosen one; none while nothing is chosen yet (a form where the server picks when nobody does). */
  readonly value: Value | undefined;
  readonly onChange: (value: Value) => void;
  /** How a choice shows its name, next to the input; the usual label by default. */
  readonly renderLabel?: (choice: Choice<Value>) => ReactNode;
  /**
   * How the choices are laid out besides the usual (side by side while they fit on one line, else under each other):
   * a grid that wraps, several in a row, for many small choices such as the colors; radios, a round mark and its
   * words under each other, for choices that are sentences; or segmented, a few short choices joined in one row
   * beside their name, for a choice that is changed often (*Show as*).
   */
  readonly look?: ChoiceGroupLook;
}

/** Follows the width of the row (and the fonts arriving): true while its choices, side by side, do not fit on one line. */
function useStackedWhenWrapped() {
  const row = useRef<HTMLDivElement>(null);
  const [stacked, setStacked] = useState(false);
  useLayoutEffect(() => {
    const node = row.current;
    // Measured as if side by side, whatever they are now: the variant is taken off and put back before anything is drawn.
    const fit = (): void => {
      if (node === null) {
        return;
      }
      const { variant } = node.dataset;
      delete node.dataset["variant"];
      const tops = new Set<number>();
      for (const child of node.children) {
        tops.add(Math.round(child.getBoundingClientRect().top));
      }
      if (variant !== undefined) {
        node.dataset["variant"] = variant;
      }
      setStacked(tops.size > 1);
    };
    fit();
    const watch = new ResizeObserver(fit);
    if (node !== null) {
      watch.observe(node);
    }
    void document.fonts.ready.then(fit);
    return () => {
      watch.disconnect();
    };
  }, []);
  return { row, stacked };
}

type OptionsProps<Value extends string> = Pick<
  ChoiceGroupProps<Value>,
  "choices" | "value" | "onChange" | "renderLabel"
> & {
  /** The name that makes the radios one group. */
  readonly group: string;
  /** Each choice shows its round mark (the radios look). */
  readonly dot?: boolean;
};

/** The choices as radios, each with its label. */
function Options<Value extends string>({
  choices,
  value,
  onChange,
  renderLabel,
  group,
  dot = false,
}: OptionsProps<Value>) {
  return choices.map((choice) => (
    <label
      key={choice.value}
      {...partOf(part.choiceGroupChoice, { variants: [choice.danger === true && "danger"] })}
    >
      <input
        {...partOf(part.choiceGroupInput)}
        type={radio}
        name={group}
        value={choice.value}
        checked={value === choice.value}
        onChange={() => {
          onChange(choice.value);
        }}
      />
      {dot ? <span {...partOf(part.choiceGroupDot)} /> : null}
      {renderLabel === undefined ? (
        <span {...partOf(part.choiceGroupLabel)}>{choice.label}</span>
      ) : (
        renderLabel(choice)
      )}
    </label>
  ));
}

/** The usual layout: side by side while they fit on one line, measured, else under each other. */
function MeasuredChoices<Value extends string>(props: OptionsProps<Value>) {
  const { row, stacked } = useStackedWhenWrapped();
  return (
    <div ref={row} {...partOf(part.choiceGroupChoices, { variants: [stacked && "stacked"] })}>
      <Options {...props} />
    </div>
  );
}

export interface ChoiceGroupFrameProps {
  /** The visible name of the group, already in the person's language. */
  readonly legend: string;
  /** The name is read out but not drawn: the row the group stands in shows it already (a row of the Details). */
  readonly hideLegend?: boolean;
  readonly children: ReactNode;
}

/**
 * The frame of every group of choices: a group named by its first line. Groups whose choices are not radios (ticks,
 * buttons, theme samples) stand in it too, so a group of choices is built one way only.
 *
 * A group named by its first line rather than a fieldset with its legend: a legend is drawn in the border of its
 * fieldset and is never a line of a grid, so a page could not set something beside the name alone (the cell of
 * *Saving…* and *Saved* of a setting). The group is the same to a screen reader.
 */
export function ChoiceGroupFrame({ legend, hideLegend = false, children }: ChoiceGroupFrameProps) {
  const name = useId();
  return (
    <Group aria-labelledby={name} {...partOf(part.choiceGroup)}>
      <div id={name} {...partOf(hideLegend ? part.visuallyHidden : part.choiceGroupLegend)}>
        {legend}
      </div>
      {children}
    </Group>
  );
}

/**
 * One choice out of a few, shown as buttons that sit side by side while they all fit on one line, and under each
 * other, as wide as the screen, when they do not: themes, spacing and the like. With the grid look the choices stand
 * in a grid that wraps instead (the colors), with the radios look under each other with their round marks, and
 * nothing is measured.
 */
export function ChoiceGroup<Value extends string>({
  legend,
  look,
  ...options
}: ChoiceGroupProps<Value>) {
  const group = useId();
  return (
    <ChoiceGroupFrame legend={legend}>
      {look === undefined ? (
        <MeasuredChoices {...options} group={group} />
      ) : (
        <div {...partOf(part.choiceGroupChoices, { variants: [look] })}>
          <Options {...options} group={group} dot={look === choiceGroupLook.radios} />
        </div>
      )}
    </ChoiceGroupFrame>
  );
}
