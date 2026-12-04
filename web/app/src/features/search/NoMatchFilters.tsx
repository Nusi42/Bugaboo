import { t } from "@bugaboo/messages";
import { part, partOf } from "@bugaboo/ui";
import type { SearchLanguage } from "@bugaboo/wasm-search";

import { filtersOf, removeFilter } from "../../shared/search-tree.ts";
import { FilterButton } from "./FilterButton.tsx";
import { filterKey, filterLabel } from "./filter-text.ts";
import { useChoiceWordsOf } from "./use-choice-words.ts";

export interface NoMatchFiltersProps {
  readonly language: SearchLanguage;
  /** How each readable field is called, by its word. */
  readonly names: Readonly<Record<string, string>>;
  /** The canonical text of the search that found nothing. */
  readonly text: string;
  /** Writes the search with one filter less. */
  readonly onText: (canonical: string) => void;
}

/**
 * The filters of a search that found nothing, each with ✕ to take it away (UX §4.2): the list that
 * found nothing shows what narrowed it, so the person sees which filter to drop.
 */
export function NoMatchFilters({ language, names, text, onText }: NoMatchFiltersProps) {
  const choiceOf = useChoiceWordsOf(language);
  const { search } = language.parse(text);
  if (search === null) {
    return null;
  }
  const nameOf = (word: string): string => names[word] ?? word;
  return (
    <ul {...partOf(part.searchFilters)} aria-label={t("search.bar.filters")}>
      {filtersOf(search).map((filter, index) => (
        <FilterButton
          key={filterKey(language, filter, index)}
          label={filterLabel(language, filter, nameOf, choiceOf)}
          removeLabel={(spoken) => t("search.bar.search-without", { filter: spoken })}
          onRemove={() => {
            onText(language.print(removeFilter(search, { index })));
          }}
        />
      ))}
    </ul>
  );
}
