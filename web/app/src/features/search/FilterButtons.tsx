import type { Expr, SearchLanguage } from "@bugaboo/wasm-search";

import { FilterButton } from "./FilterButton.tsx";
import { useChoiceWords, useFieldName } from "./field-name-context.ts";
import { filterKey, filterLabel } from "./filter-text.ts";

export interface FilterButtonsProps {
  readonly language: SearchLanguage;
  readonly filters: readonly Expr[];
  /** The place of a filter that is shown elsewhere (the words box), not as a button. */
  readonly except?: number | undefined;
  /** A filter was pressed: it is changed in its own window. */
  readonly onChange: (filter: Expr, index: number) => void;
  /** The ✕ of a filter was pressed. */
  readonly onRemove: (index: number) => void;
}

/** The filters as buttons (UX design section 4.3): the rows of a list of filters, in the search bar and in an *Any of*. */
export function FilterButtons({
  language,
  filters,
  except,
  onChange,
  onRemove,
}: FilterButtonsProps) {
  const nameOf = useFieldName();
  const choiceOf = useChoiceWords();
  return filters.map((filter, index) =>
    index === except ? null : (
      <FilterButton
        key={filterKey(language, filter, index)}
        label={filterLabel(language, filter, nameOf, choiceOf)}
        onChange={() => {
          onChange(filter, index);
        }}
        onRemove={() => {
          onRemove(index);
        }}
      />
    ),
  );
}
