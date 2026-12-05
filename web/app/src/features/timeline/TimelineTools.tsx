import { t } from "@bugaboo/messages";
import {
  Button,
  buttonLook,
  ChoiceGroup,
  choiceGroupLook,
  Icon,
  iconName,
  iconSize,
  part,
  partOf,
  selectLook,
  Switch,
} from "@bugaboo/ui";
import type { ReactNode } from "react";

import { zoomWords, type ListView, type ZoomWord } from "../../shared/list-view.ts";
import type { OwnColumns } from "../issues/index.ts";
import { ViewChoices, type SearchFieldsAnswer } from "../search/index.ts";
import { DatesFrom } from "./DatesFrom.tsx";
import { DriversSwitch } from "./DriversSwitch.tsx";

export interface TimelineToolsProps {
  readonly view: ListView;
  readonly onView: (view: ListView) => void;
  readonly fields: SearchFieldsAnswer;
  readonly own: OwnColumns;
  readonly onStep: (direction: -1 | 1) => void;
  readonly onToday: () => void;
  /** A phone shows the seven weeks of its list: it has no zoom and no steps through time. */
  readonly phone: boolean;
  /** The Legend at the end of the tools: none on a phone. */
  readonly legend: ReactNode;
  /** *Warnings (3)*: how many are open, and whether their list is shown. */
  readonly warnings: {
    readonly count: number;
    readonly open: boolean;
    readonly onToggle: () => void;
  };
}

/** The name of each zoom: *Days · Weeks · Months · Quarters*. */
const zoomNames = {
  day: "timeline.zoom-day",
  week: "timeline.zoom-week",
  month: "timeline.zoom-month",
  quarter: "timeline.zoom-quarter",
} as const satisfies Readonly<Record<ZoomWord, string>>;

/** *Earlier*, *Today* and *Later*: the steps through time. */
function TimeSteps({ onStep, onToday }: Pick<TimelineToolsProps, "onStep" | "onToday">) {
  return (
    <div {...partOf(part.timelineSteps)}>
      <Button
        look={buttonLook.quiet}
        onPress={() => {
          onStep(-1);
        }}
      >
        {t("timeline.earlier")}
      </Button>
      <Button look={buttonLook.quiet} onPress={onToday}>
        {t("timeline.today")}
      </Button>
      <Button
        look={buttonLook.quiet}
        onPress={() => {
          onStep(1);
        }}
      >
        {t("timeline.later")}
      </Button>
    </div>
  );
}

/**
 * The tools over the timeline (UX §4.7): *Show as* and *Group by*, which date fields the bars use
 * (*Dates from*), *Plan by effort*, on a phone *Deadline drivers*, the zoom, the steps through time with *Today*, and the Legend at the end. Every choice
 * is part of the view, kept in the address and saved with the search. A phone has no zoom and no
 * steps, and its *Show as* and *Group by* are in the sheet of the filters, so the list has the room.
 */
export function TimelineTools(props: TimelineToolsProps) {
  const { view, onView, fields, own, onStep, onToday, phone, legend, warnings } = props;
  const { timeline } = view;
  return (
    <div {...partOf(part.timelineTools)}>
      {/* On a phone *Show as* and *Group by* are in the sheet of the filters, as for a list (UX §4.2). */}
      {phone ? null : (
        <ViewChoices view={view} fields={fields} onView={onView} look={selectLook.inline} />
      )}
      <DatesFrom view={view} onView={onView} names={fields.names} own={own} />
      <Switch
        label={t("timeline.plan-by-effort")}
        isSelected={timeline.plan_by_effort ?? false}
        onChange={(on) => {
          onView({ ...view, timeline: { ...timeline, plan_by_effort: on } });
        }}
      />
      {/* On a computer *Deadline drivers* is the Legend's item of the outline. */}
      {phone ? <DriversSwitch view={view} onView={onView} /> : null}
      {phone ? null : (
        <>
          <ChoiceGroup
            legend={t("timeline.zoom")}
            look={choiceGroupLook.segmented}
            choices={zoomWords.map((zoom) => ({ value: zoom, label: t(zoomNames[zoom]) }))}
            value={timeline.zoom}
            onChange={(zoom) => {
              onView({ ...view, timeline: { ...timeline, zoom } });
            }}
          />
          <TimeSteps onStep={onStep} onToday={onToday} />
        </>
      )}
      <Button look={buttonLook.quiet} aria-expanded={warnings.open} onPress={warnings.onToggle}>
        <Icon name={iconName.warning} size={iconSize.small} />
        {t("timeline.warnings", { count: warnings.count })}
      </Button>
      {legend}
    </div>
  );
}
