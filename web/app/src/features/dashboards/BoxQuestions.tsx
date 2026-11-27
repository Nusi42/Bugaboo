import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { part, partOf } from "@bugaboo/ui";
import { useState } from "react";

import { ChangeRelease, ProjectChoice } from "../issues/index.ts";
import { useProject } from "../projects/index.ts";
import { ReleasePicker, type ReleaseRef } from "../releases/index.ts";
import type { BoxAnswers } from "./ready-made.ts";

export interface BoxQuestionsProps {
  /** What the box asks. */
  readonly asks: Schema<"BoxAsks">;
  /** What the person answered so far. */
  readonly answers: BoxAnswers;
  readonly onChange: (answers: BoxAnswers) => void;
}

/** The release of the box, by the picker of releases of the project: *Choose a release*, then its name and *Change*. */
function ReleaseQuestion({
  project,
  release,
  onPick,
}: {
  readonly project: string;
  readonly release: ReleaseRef | undefined;
  readonly onPick: (release: ReleaseRef | undefined) => void;
}) {
  const [picking, setPicking] = useState(false);
  const name = t("dashboards.ask-release");
  return (
    <div {...partOf(part.field)}>
      <span {...partOf(part.fieldLabel)}>{name}</span>
      <span {...partOf(part.row)}>
        {release === undefined ? null : <strong {...partOf(part.strong)}>{release.name}</strong>}
        <ChangeRelease
          name={name}
          empty={release === undefined}
          onPress={() => {
            setPicking(true);
          }}
        />
      </span>
      <ReleasePicker
        isOpen={picking}
        onClose={() => {
          setPicking(false);
        }}
        project={project}
        title={name}
        held={release === undefined ? [] : [release]}
        several={false}
        onChange={(chosen) => {
          onPick(chosen[0]);
        }}
      />
    </div>
  );
}

/**
 * What a ready-made box asks before it is added (UX §4.10): a project, by the picker of projects of
 * a new issue, and for a box of a release one of the releases offered there, by the picker of
 * releases. Another project takes the release away: it may not be offered there.
 */
export function BoxQuestions({ asks, answers, onChange }: BoxQuestionsProps) {
  const project = useProject(answers.project).data;
  return (
    <div {...partOf(part.stack)}>
      <ProjectChoice
        name={project?.project.name}
        shortName={answers.project}
        onPick={(picked) => {
          onChange({ project: picked });
        }}
      />
      {asks === "release" && answers.project !== undefined ? (
        <ReleaseQuestion
          project={answers.project}
          release={answers.release}
          onPick={(release) => {
            onChange({ ...answers, release });
          }}
        />
      ) : null}
    </div>
  );
}
