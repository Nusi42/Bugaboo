import { partOf, part, useLayout } from "@bugaboo/ui";
import { useRef, useState } from "react";
import { Autocomplete } from "react-aria-components";

import { QuickResults } from "./QuickResults.tsx";
import { QuickSearchFoot } from "./QuickSearchFoot.tsx";
import { QuickSearchHead } from "./QuickSearchHead.tsx";
import { groupsFor } from "./quick-search-collect.ts";
import { useFreshList } from "./use-fresh-list.ts";
import { useOpenResult } from "./use-open-result.ts";
import { useQuickResults } from "./use-quick-results.ts";

/** The inside of the dialog, made new every time the dialog opens so the box starts empty. */
export function QuickSearchBox() {
  const [query, setQuery] = useState("");
  const all = useQuickResults(query);
  // Before a word is typed the window offers saved searches and actions, not every page (UX §6.2).
  const found = { ...all, groups: groupsFor(all.groups, query) };
  const open = useOpenResult(found.groups);
  const root = useRef<HTMLDivElement>(null);
  const phone = useLayout() === "phone";
  // The list is made new when the typing pause ends and when the answer lands, so its first result
  // has the focus Enter opens. The box's own focus of the first result when a letter is typed
  // (`disableAutoFocusFirst`) waits half a second and then names the row it saw at the time, which
  // may be gone by then.
  const fresh = useFreshList(root, found.waiting, found.quiet);
  return (
    <Autocomplete disableAutoFocusFirst inputValue={query} onInputChange={setQuery}>
      <div ref={root} {...partOf(part.quickSearch)}>
        <QuickSearchHead query={query} onQuery={setQuery} />
        <QuickResults found={found} query={query} listKey={fresh} onOpen={open} />
        {phone ? null : <QuickSearchFoot />}
      </div>
    </Autocomplete>
  );
}
