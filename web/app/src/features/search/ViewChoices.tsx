import { t } from "@bugaboo/messages";
import {
  ChoiceGroup,
  choiceGroupLook,
  Icon,
  iconSize,
  part,
  partOf,
  SelectField,
  selectLook,
  type SelectLook,
} from "@bugaboo/ui";
import { useEffect, useRef, type ReactNode } from "react";

import { notGroupable } from "../../shared/list-columns.ts";
import {
  noGrouping,
  timelineStartGroup,
  type ListView,
  type ShownAs,
} from "../../shared/list-view.ts";
import { shownAsChoices, shownAsIcon } from "../../shared/shown-as.ts";
import { timelineGroupable, type SearchFieldsAnswer } from "./search-fields.ts";

/** How the results of a search are shown, and the way to change it. */
export interface ListViewControl {
  readonly view: ListView;
  readonly onView: (view: ListView) => void;
}

export interface ViewChoicesProps extends ListViewControl {
  readonly fields: Pick<SearchFieldsAnswer, "names" | "timelineGroups">;
  /** What stands after *Group by* (the button *Customize* on a computer). */
  readonly end?: ReactNode;
  /** How *Group by* looks: quiet words above a list on a computer, a box in the *Filters* sheet. */
  readonly look?: SelectLook;
}

/** A list can be grouped by every field the person may read but a long text and the Issue ID. */
function listGroupable(word: string): boolean {
  return !notGroupable.has(word);
}

/** The fields the results of a view of this kind can be grouped by, by their words. */
function groupableOf(kind: ShownAs, fields: Pick<SearchFieldsAnswer, "timelineGroups">) {
  return kind === "timeline" ? timelineGroupable(fields) : listGroupable;
}

/** The fields the results can be grouped by. */
function groupChoicesOf(
  fields: Pick<SearchFieldsAnswer, "names">,
  groupable: (word: string) => boolean,
) {
  return Object.keys(fields.names)
    .filter((word) => groupable(word))
    .map((word) => ({ value: word, label: fields.names[word] ?? word }));
}

/** A choice of *Show as* had the focus when it changed the view, whose new tools take it over. */
let keepFocus = false;

/** The ways to show the results, with their names. */
const shownAsNamed = shownAsChoices.map((choice) => ({
  value: choice.value,
  label: t(choice.label),
}));

/**
 * *Show as* (UX §4.3): above the results on a computer a group of five buttons, each with its icon,
 * that the arrow keys move through; a list to pick from in the *Filters* sheet of a phone.
 */
function ShownAsChoice({ view, onView, look }: ListViewControl & { readonly look: SelectLook }) {
  const holder = useRef<HTMLDivElement>(null);
  // Another view draws its own *Show as*: the choice that has the focus keeps it there, so the arrow keys go on.
  useEffect(() => {
    if (keepFocus) {
      keepFocus = false;
      holder.current?.querySelector<HTMLInputElement>("input:checked")?.focus();
    }
  }, []);
  const change = (kind: ShownAs): void => {
    keepFocus = holder.current?.contains(document.activeElement) ?? false;
    const starts = kind === "timeline" && view.kind !== "timeline";
    onView({ ...view, kind, groupBy: starts ? timelineStartGroup : view.groupBy });
  };
  return look === selectLook.inline ? (
    <div ref={holder} {...partOf(part.showAs)}>
      <ChoiceGroup
        legend={t("timeline.show-as")}
        look={choiceGroupLook.segmented}
        choices={shownAsNamed}
        value={view.kind}
        onChange={change}
        renderLabel={(choice) => (
          <span {...partOf(part.choiceGroupLabel)}>
            <Icon name={shownAsIcon(choice.value)} size={iconSize.small} />
            {/* In a low window the words are not drawn beside the icon, and the name shows as a tip instead. */}
            <span {...partOf(part.showAsWords)}>{choice.label}</span>
            <span aria-hidden {...partOf(part.showAsTip)}>
              {choice.label}
            </span>
          </span>
        )}
      />
    </div>
  ) : (
    <SelectField
      label={t("timeline.show-as")}
      look={look}
      choices={shownAsNamed}
      value={view.kind}
      onChange={change}
    />
  );
}

/**
 * *Show as* and *Group by* any field the person may read (UX section 4.2): above the list on a
 * computer, in the *Filters* sheet on a phone (M5 exit decision D2). *Spacing* is no choice of a
 * list: every screen follows the person's *Spacing* in *My settings › Appearance* (ADR-0034,
 * amendment). A timeline starts grouped by goal (UX §4.7); a board has no *Group by*: its rows come with its *Customize* (UX §4.6).
 */
export function ViewChoices({
  view,
  fields,
  onView,
  end,
  look = selectLook.box,
}: ViewChoicesProps) {
  const groupable = groupableOf(view.kind, fields);
  const groups = groupChoicesOf(fields, groupable);
  const grouped =
    view.groupBy !== null && Object.hasOwn(fields.names, view.groupBy) && groupable(view.groupBy);
  return (
    <>
      <ShownAsChoice view={view} onView={onView} look={look} />
      {/* The map stands in columns by steps away, the rows of a board are chosen in its *Customize*, and a calendar stands its issues on days: none of them has groups. */}
      {view.kind === "map" || view.kind === "board" || view.kind === "calendar" ? null : (
        <SelectField
          label={t("issues.group-by")}
          look={look}
          choices={[{ value: noGrouping, label: t("issues.group-by-none") }, ...groups]}
          value={grouped ? (view.groupBy ?? noGrouping) : noGrouping}
          onChange={(value) => {
            onView({ ...view, groupBy: value === noGrouping ? null : value });
          }}
        />
      )}
      {end}
    </>
  );
}
