import { t } from "@bugaboo/messages";
import { SearchField } from "@bugaboo/ui";

/** The box of *Search documents*: one name and one clear button in the documents of a project and on the page of all. */
export function SearchBox({
  value,
  onChange,
  focusOnAppear = false,
}: {
  readonly value: string;
  readonly onChange: (value: string) => void;
  readonly focusOnAppear?: boolean;
}) {
  return (
    <SearchField
      label={t("documents.search-label")}
      placeholder={t("documents.search-placeholder")}
      clearLabel={t("search.clear")}
      value={value}
      onChange={onChange}
      focusOnAppear={focusOnAppear}
    />
  );
}
