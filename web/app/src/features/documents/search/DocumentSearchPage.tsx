import { t } from "@bugaboo/messages";
import { Card } from "@bugaboo/ui";
import { useState } from "react";

import { usePageTitle } from "../../../shared/use-page.ts";
import { SearchBox } from "./SearchBox.tsx";
import { SearchHits } from "./SearchHits.tsx";

/**
 * *Search documents* on its own page, `/search/documents` (DOC-05, UX §4.8): the words typed are looked for in the names,
 * the pages and the files of the documents of every project the person sees. A hit shows where it was found.
 */
export function DocumentSearchPage() {
  usePageTitle(t("documents.search-label"));
  const [words, setWords] = useState("");
  return (
    <Card heading={t("documents.search-label")} level={1}>
      <SearchBox value={words} onChange={setWords} focusOnAppear />
      <SearchHits words={words} project={null} />
    </Card>
  );
}
