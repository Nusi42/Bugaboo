import { t } from "@bugaboo/messages";
import { Button, part, partOf } from "@bugaboo/ui";

import { NoMatchFilters, useSearchFields } from "../search/index.ts";
import { useListContext } from "./list-context.ts";
import { NoIssues } from "./NoIssues.tsx";

/**
 * A list with nothing in it says so in one sentence and offers the one thing to do (UX §6.1): a
 * project without issues offers the first one, a search that finds none shows its filters, each with
 * ✕ to take it away, and offers to take them all away.
 */
export function ListEmpty() {
  const { search, project, language, onSearch } = useListContext();
  const names = useSearchFields(search.within).data?.names;
  if (search.text === "" && project !== undefined) {
    return <NoIssues project={project} />;
  }
  return (
    <div {...partOf(part.listNothing)}>
      <p {...partOf(part.text)}>{t("search.found-none")}</p>
      {search.text === "" || names === undefined ? null : (
        <NoMatchFilters language={language} names={names} text={search.text} onText={onSearch} />
      )}
      {search.text === "" ? null : (
        <Button
          onPress={() => {
            onSearch("");
          }}
        >
          {t("issues.remove-filters")}
        </Button>
      )}
    </div>
  );
}
