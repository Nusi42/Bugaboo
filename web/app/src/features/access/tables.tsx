import { t, type MessageKey } from "@bugaboo/messages";
import { Button, buttonLook, partOf, part } from "@bugaboo/ui";
import { useState } from "react";

import { fieldNameOf } from "../../shared/field-names.ts";
import { IssueTypeChooser } from "../issue-types/index.ts";
import { LevelTableView } from "./LevelTableView.tsx";
import { peopleSentence } from "../../shared/people-sentence.ts";
import type { FieldKeyCode, FieldLevelCode, PeopleLevelCode } from "./levels.ts";
import { useFieldPermissions, usePeopleVisibility } from "./use-levels.ts";

/** *More options* of the field permissions: the issue type whose levels the table shows (ADR-0027). */
function TypeOptions({
  type,
  onChange,
}: {
  readonly type: string | undefined;
  readonly onChange: (issueType: string | undefined) => void;
}) {
  return (
    <div {...partOf(part.stack)}>
      <IssueTypeChooser
        label={t("field-permissions.type-chooser")}
        type={type}
        onChange={onChange}
      />
      <p {...partOf(part.muted)}>
        {type === undefined
          ? t("field-permissions.type-help")
          : t("field-permissions.type-help-chosen")}
      </p>
    </div>
  );
}

/** What a field is called: an own field by its name, a field of the catalogue by its message. */
function fieldName(field: FieldKeyCode, name: string | null | undefined): string {
  return fieldNameOf({ code: field, name });
}

/** The sentence of each level of a field, which names the fields the role has at that level. */
const fieldSentenceOf = {
  "can-change": "field-permissions.preview-can-change",
  "can-see": "field-permissions.preview-can-see",
  hidden: "field-permissions.preview-hidden",
} as const satisfies Readonly<Record<FieldLevelCode, MessageKey>>;

/** What a role sees of the fields at a level, in a sentence of the preview. */
function fieldSentence(level: FieldLevelCode, fields: string): string {
  return t(fieldSentenceOf[level], { fields });
}

/** The field permissions of a place: the whole organization, or a project (an ID). */
export function FieldPermissionsTable({ project }: { readonly project?: string }) {
  const [more, setMore] = useState(false);
  const [issueType, setIssueType] = useState<string>();
  const levels = useFieldPermissions(project, issueType);
  return (
    <div {...partOf(part.stack)}>
      <div {...partOf(part.row)}>
        <Button
          look={buttonLook.quiet}
          onPress={() => {
            if (more) {
              setIssueType(undefined);
            }
            setMore(!more);
          }}
        >
          {more ? t("field-permissions.fewer-options") : t("field-permissions.more-options")}
        </Button>
      </div>
      {more ? <TypeOptions type={issueType} onChange={setIssueType} /> : null}
      <LevelTableView
        levels={levels}
        subjectName={fieldName}
        levelName={(level) => t(`field-level.${level}`)}
        markName={(level) => t(fieldMark[level])}
        subjectHeading={t("access.field")}
        tableName={t("field-permissions.table-name")}
        sentence={fieldSentence}
      />
    </div>
  );
}

/** The short mark of each level of a field in a compact cell (UX §5.2). */
const fieldMark: Readonly<Record<FieldLevelCode, MessageKey>> = {
  hidden: "access.mark-hidden",
  "can-see": "access.mark-see",
  "can-change": "access.mark-change",
};

/** The short mark of each level of people information in a compact cell (UX §5.2). */
const peopleMark: Readonly<Record<PeopleLevelCode, MessageKey>> = {
  names: "access.mark-names",
  "role-only": "access.mark-role",
  hidden: "access.mark-hidden",
};

/** *Who sees people* of a place: the whole organization, or a project (an ID). */
export function PeopleVisibilityTable({ project }: { readonly project?: string }) {
  const levels = usePeopleVisibility(project);
  return (
    <LevelTableView
      levels={levels}
      subjectName={(kind) => t(`people-kind.${kind}`)}
      levelName={(level) => t(`people-level.${level}`)}
      markName={(level) => t(peopleMark[level])}
      subjectHeading={t("access.kind")}
      tableName={t("people-visibility.table-name")}
      sentence={peopleSentence}
    />
  );
}
