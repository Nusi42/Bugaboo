import { t } from "@bugaboo/messages";
import { Checkbox, partOf, part, SearchField, ShowMoreOf } from "@bugaboo/ui";
import { useState } from "react";

import { choicesOf } from "../../shared/choices.ts";
import { useChoices } from "../roles/index.ts";
import type { DocumentShown } from "./documents.ts";

/** A group to choose: its ID and its name. */
interface Choice {
  readonly id: string;
  readonly name: string;
}

interface PickerProps {
  readonly entry: DocumentShown;
  readonly chosen: readonly string[];
  readonly onChange: (groups: readonly string[]) => void;
}

/** The search box and the groups with the chosen ones ticked; `more` stands under the list. */
function Choices({
  choices,
  search,
  onSearch,
  chosen,
  onChange,
  more,
}: Pick<PickerProps, "chosen" | "onChange"> & {
  readonly choices: readonly Choice[];
  readonly search: string;
  readonly onSearch: (search: string) => void;
  readonly more?: React.ReactNode;
}) {
  return (
    <>
      <SearchField
        label={t("documents.restricted.search")}
        value={search}
        onChange={onSearch}
        clearLabel={t("search.clear")}
      />
      <ul {...partOf(part.list)} aria-label={t("documents.restricted.groups")}>
        {choices.map((group) => (
          <li key={group.id}>
            <Checkbox
              label={group.name}
              isSelected={chosen.includes(group.id)}
              onChange={(on) => {
                onChange(on ? [...chosen, group.id] : chosen.filter((each) => each !== group.id));
              }}
            />
          </li>
        ))}
      </ul>
      {more}
    </>
  );
}

/** The groups of the project to choose from by name, a page at a time: the ones found by the search, and the ones it is restricted to already. */
function AnyGroup({ entry, chosen, onChange }: PickerProps) {
  const [search, setSearch] = useState("");
  const found = useChoices("group", entry.project.id, search);
  const own = entry.restriction.own?.groups ?? [];
  const shown = choicesOf(found.data?.pages);
  const missing = own.filter((group) => !shown.some((each) => each.id === group.id));
  return (
    <Choices
      choices={[...missing, ...shown]}
      search={search}
      onSearch={setSearch}
      chosen={chosen}
      onChange={onChange}
      more={<ShowMoreOf label={t("documents.restricted.show-more")} list={found} />}
    />
  );
}

/** Only the groups the folders above allow (UX §4.8): they are few, so the search narrows the list here. */
function AllowedGroup({
  allowed,
  chosen,
  onChange,
}: Pick<PickerProps, "chosen" | "onChange"> & { readonly allowed: readonly Choice[] }) {
  const [search, setSearch] = useState("");
  const needle = search.trim().toLowerCase();
  const shown = allowed.filter((group) => group.name.toLowerCase().includes(needle));
  return (
    <Choices
      choices={shown}
      search={search}
      onSearch={setSearch}
      chosen={chosen}
      onChange={onChange}
    />
  );
}

/**
 * The groups to choose from, with the ones chosen ticked. Inside a restricted folder only the groups of the folder above
 * are listed, as the server allows no others; elsewhere the groups of the project, by name, a page at a time.
 */
export function GroupPicker(props: PickerProps) {
  const allowed = props.entry.restriction.allowed_groups;
  return allowed === undefined || allowed === null ? (
    <AnyGroup {...props} />
  ) : (
    <AllowedGroup allowed={allowed} chosen={props.chosen} onChange={props.onChange} />
  );
}
