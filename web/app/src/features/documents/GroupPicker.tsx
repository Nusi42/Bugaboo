import { t } from "@bugaboo/messages";
import { Checkbox, partOf, part, SearchField, ShowMoreOf } from "@bugaboo/ui";
import { useState } from "react";

import { choicesOf } from "../../shared/choices.ts";
import { useChoices } from "../roles/index.ts";
import type { DocumentShown } from "./documents.ts";

/** The groups to choose from: the ones found by the search, and the ones it is restricted to already. */
function useGroupChoices(project: string, entry: DocumentShown, search: string) {
  const found = useChoices("group", project, search);
  const own = entry.restriction.own?.groups ?? [];
  const shown = choicesOf(found.data?.pages);
  const missing = own.filter((group) => !shown.some((each) => each.id === group.id));
  return { found, choices: [...missing, ...shown] };
}

/** The groups of the project to choose from by name, a page at a time, with the ones chosen ticked. */
export function GroupPicker({
  project,
  entry,
  chosen,
  onChange,
}: {
  readonly project: string;
  readonly entry: DocumentShown;
  readonly chosen: readonly string[];
  readonly onChange: (groups: readonly string[]) => void;
}) {
  const [search, setSearch] = useState("");
  const { found, choices } = useGroupChoices(project, entry, search);
  return (
    <>
      <SearchField
        label={t("documents.restricted.search")}
        value={search}
        onChange={setSearch}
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
      <ShowMoreOf label={t("documents.restricted.show-more")} list={found} />
    </>
  );
}
