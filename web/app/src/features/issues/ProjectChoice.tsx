import { t } from "@bugaboo/messages";
import {
  Button,
  buttonLook,
  partOf,
  part,
  PickerOption,
  PickOverlay,
  SearchPicker,
} from "@bugaboo/ui";
import { useState, type ReactNode } from "react";

import { pageSize } from "../../shared/paged.ts";
import { pickerStatus, usePickerFrame } from "../../shared/picker-status.ts";
import { linesOf, useProjectList } from "../projects/index.ts";
import { projectChoiceOpens, type ProjectChoiceOpens } from "./project-choice-opens.ts";

export interface ProjectChoiceProps {
  /** The name of the project that is chosen, if one is. */
  readonly name: string | undefined;
  /** The short name of the project that is chosen. */
  readonly shortName: string | undefined;
  /** Called with the short name of the project that is picked. */
  readonly onPick: (shortName: string) => void;
  /** Where the projects to choose from stand; in the page when not given. */
  readonly opens?: ProjectChoiceOpens;
}

/** The projects the person finds by searching, one to pick. */
function Picker({
  shortName,
  onPick,
  focusSearch = false,
}: Pick<ProjectChoiceProps, "shortName" | "onPick"> & { readonly focusSearch?: boolean }) {
  const { words, group, frame } = usePickerFrame();
  const found = useProjectList({ search: words }, pageSize.short);
  const projects = linesOf(found.data?.pages);
  return (
    <SearchPicker
      legend={t("issues.project")}
      focusSearch={focusSearch}
      searchLabel={t("projects.picker-search")}
      listLabel={t("projects.picker-list")}
      {...frame}
      {...pickerStatus(found, projects.length, {
        nothing: t("projects.picker-nothing"),
        more: t("projects.picker-more"),
      })}
    >
      {projects.map((project) => (
        <PickerOption
          key={project.id}
          group={group}
          checked={project.shortName === shortName}
          label={project.name}
          hint={project.shortName}
          onPick={() => {
            onPick(project.shortName);
          }}
        />
      ))}
    </SearchPicker>
  );
}

/** The name of the field, the project that is chosen and the button that goes to the choice. */
function ChosenRow({
  name,
  button,
}: {
  readonly name: string | undefined;
  readonly button: ReactNode;
}) {
  return (
    <div {...partOf(part.field)}>
      <span {...partOf(part.fieldLabel)}>{t("issues.project")}</span>
      <span {...partOf(part.row)}>
        {name === undefined ? null : <strong {...partOf(part.strong)}>{name}</strong>}
        {button}
      </span>
    </div>
  );
}

/** The choice over the form: a button opens the search and the projects under it, and pushes nothing (UX §6.4). */
function ChosenOver({ name, shortName, onPick }: ProjectChoiceProps) {
  return (
    <ChosenRow
      name={name}
      button={
        <PickOverlay
          label={t("issues.project")}
          heading={t("issues.choose-project")}
          cancelLabel={t("common.cancel")}
          renderTrigger={(onOpen) => (
            <Button
              look={name === undefined ? buttonLook.plain : buttonLook.quiet}
              {...(onOpen === undefined ? {} : { onPress: onOpen })}
            >
              {name === undefined ? t("issues.choose-project") : t("issues.change")}
            </Button>
          )}
        >
          {(close) => (
            <div {...partOf(part.pickOverlay)}>
              <Picker
                focusSearch
                shortName={shortName}
                onPick={(picked) => {
                  onPick(picked);
                  close();
                }}
              />
            </div>
          )}
        </PickOverlay>
      }
    />
  );
}

/**
 * The first question of the new-issue form (UX §4.5): which project. A project that is known (the
 * one the person was looking at) is named with a button to change it; without one the picker is
 * shown. Where the form is a window, the choice opens over it (`over`): a list that is shown in
 * the page grows and shrinks with every letter typed, and so does the window around it.
 */
export function ProjectChoice({
  name,
  shortName,
  onPick,
  opens = projectChoiceOpens.inPlace,
}: ProjectChoiceProps) {
  const [changing, setChanging] = useState(false);
  if (opens === projectChoiceOpens.over) {
    return <ChosenOver name={name} shortName={shortName} onPick={onPick} />;
  }
  if (name !== undefined && !changing) {
    return (
      <ChosenRow
        name={name}
        button={
          <Button
            look={buttonLook.quiet}
            onPress={() => {
              setChanging(true);
            }}
          >
            {t("issues.change")}
          </Button>
        }
      />
    );
  }
  return (
    <Picker
      shortName={shortName}
      onPick={(picked) => {
        onPick(picked);
        setChanging(false);
      }}
    />
  );
}
