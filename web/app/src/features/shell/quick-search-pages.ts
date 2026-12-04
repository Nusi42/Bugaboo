import { t } from "@bugaboo/messages";
import { containsEveryWord } from "@bugaboo/ui";

import { placeAt, placesFor } from "../../shared/places.ts";
import type { QuickResult, QuickSearchAsker, QuickSearchSource } from "./quick-search-sources.ts";

/**
 * The pages of the app: every screen that exists and that this person may open, with its icon and
 * the section it stands in. The empty window of quick search does not offer them (UX §6.2); the
 * choice of the start page lists them all.
 */
function findPages(query: string, asker: QuickSearchAsker): readonly QuickResult[] {
  return placesFor(asker.permissions)
    .filter((place) => place.listed)
    .flatMap((place) => {
      const parent = place.parent === null ? undefined : placeAt(place.parent);
      const section = parent === undefined || parent.parent === null ? undefined : t(parent.name);
      const title = t(place.name);
      const words = place.words === undefined ? "" : t(place.words);
      return containsEveryWord(`${title} ${section ?? ""} ${words}`, query)
        ? [
            {
              id: place.path,
              title,
              path: place.path,
              icon: place.icon,
              ...(section === undefined ? {} : { place: section }),
            },
          ]
        : [];
    });
}

/** The source of the pages of the app (UX §6.2). Projects and issues are sources of their own. */
export const pagesSource: QuickSearchSource = {
  id: "pages",
  heading: t("search.pages"),
  startsOn: true,
  search: findPages,
};
