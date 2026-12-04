import { t } from "@bugaboo/messages";
import { Icon, iconSize, part, partOf, PickerChoice, SearchPicker } from "@bugaboo/ui";
import { iconName, type IconName } from "@bugaboo/ui/icons";
import type { Field, FieldKind, ReadableFields } from "@bugaboo/wasm-search";
import { useId, useState } from "react";

import { useFieldName, type FieldNameOf } from "./field-name-context.ts";

export interface FieldPickerProps {
  readonly fields: ReadableFields;
  readonly onPick: (field: Field) => void;
}

/** How many of the fields the server gives first (the ones used most) stand under *Most used*. */
const MOST_USED = 6;

/** The icon of each kind of field, so a field is found by what it holds as well as by its name (UX §4.3). */
const kindIcons: Readonly<Record<FieldKind, IconName>> = {
  text: iconName.text,
  number: iconName.number,
  duration: iconName.clock,
  date: iconName.date,
  choice: iconName.choice,
  person: iconName.person,
  project: iconName.projects,
  issue: iconName.issues,
};

/** The fields whose name or word has the words typed in it. */
function matching(fields: ReadableFields, words: string, nameOf: FieldNameOf): readonly Field[] {
  const wanted = words.trim().toLowerCase();
  return fields.fields.filter(
    (field) =>
      wanted === "" ||
      nameOf(field.word).toLowerCase().includes(wanted) ||
      field.word.toLowerCase().includes(wanted),
  );
}

/** One group of fields under its heading; none when it holds no field. */
function FieldGroup({
  heading,
  fields,
  nameOf,
  onPick,
}: {
  readonly heading: string;
  readonly fields: readonly Field[];
  readonly nameOf: FieldNameOf;
  readonly onPick: (field: Field) => void;
}) {
  const headingId = useId();
  if (fields.length === 0) {
    return null;
  }
  return (
    <li {...partOf(part.searchFieldGroup)}>
      <p id={headingId} {...partOf(part.searchFieldGroupHeading)}>
        {heading}
      </p>
      <ul {...partOf(part.searchFieldGroupList)} aria-labelledby={headingId}>
        {fields.map((field) => (
          <PickerChoice
            key={field.word}
            label={
              <>
                <Icon name={kindIcons[field.kind]} size={iconSize.small} />
                {nameOf(field.word)}
              </>
            }
            accessibleName={t("search.bar.filter-by", { field: nameOf(field.word) })}
            onPick={() => {
              onPick(field);
            }}
          />
        ))}
      </ul>
    </li>
  );
}

/**
 * The fields the person may read, with a box to find them that has the focus at once (letters typed
 * narrow the list): the ones used most first (the order the server gives) under *Most used*, the
 * rest by name under *All fields*, each with the icon of its kind.
 */
export function FieldPicker({ fields, onPick }: FieldPickerProps) {
  const [words, setWords] = useState("");
  const nameOf = useFieldName();
  const found = matching(fields, words, nameOf);
  const most = new Set(fields.fields.slice(0, MOST_USED).map((field) => field.word));
  const rest = found
    .filter((field) => !most.has(field.word))
    .toSorted((first, second) => nameOf(first.word).localeCompare(nameOf(second.word)));
  return (
    <SearchPicker
      legend={t("search.bar.fields-legend")}
      searchLabel={t("search.bar.fields-search")}
      clearLabel={t("search.bar.fields-clear")}
      listLabel={t("search.bar.fields-list")}
      focusSearch
      query={words}
      onQuery={setWords}
      failed={undefined}
      nothing={found.length === 0 ? t("search.bar.fields-none") : undefined}
      more={undefined}
    >
      <FieldGroup
        heading={t("search.bar.fields-most-used")}
        fields={found.filter((field) => most.has(field.word))}
        nameOf={nameOf}
        onPick={onPick}
      />
      <FieldGroup
        heading={t("search.bar.fields-all")}
        fields={rest}
        nameOf={nameOf}
        onPick={onPick}
      />
    </SearchPicker>
  );
}
