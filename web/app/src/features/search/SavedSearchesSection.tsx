import { t } from "@bugaboo/messages";
import { iconName } from "@bugaboo/ui";

import { itemsOf } from "../../shared/paged.ts";
import { savedSearchAddress } from "../../shared/paths.ts";
import { shownAsIcon } from "../../shared/shown-as.ts";
import { madeListShown, MineAndShared, type SidebarSectionView } from "../shell/index.ts";
import { savedHeading, useSavedList, savedSet, type SavedSearch } from "./saved-searches.ts";

export interface SavedSearchesSectionProps {
  readonly view: SidebarSectionView;
}

/** The saved searches of a list, each with the icon of how it shows its results (UX §4.3). */
function withIcons(items: readonly SavedSearch[]) {
  return items.map((item) => ({ ...item, icon: shownAsIcon(item.presentation.view) }));
}

/**
 * *Saved searches* in the sidebar (UX design section 4.3): the ones the person made, then the ones
 * shared with them, each with who made it and the icon of how it shows, in two sub-groups. The page of *Search* is not one of
 * them: it stands with the start page above. A saved search opens at its own address.
 */
export function SavedSearchesSection({ view }: SavedSearchesSectionProps) {
  const mine = useSavedList(savedSet.mine, madeListShown);
  const shared = useSavedList(savedSet.shared, madeListShown);
  return (
    <MineAndShared
      view={view}
      heading={savedHeading}
      icon={iconName.search}
      mine={{ ...mine, items: withIcons(itemsOf(mine.data?.pages)) }}
      shared={{ ...shared, items: withIcons(itemsOf(shared.data?.pages)) }}
      addressOf={savedSearchAddress}
      none={t("search.saved-none")}
    />
  );
}
