import { t } from "@bugaboo/messages";
import { Button, buttonLook, partOf, part } from "@bugaboo/ui";
import { useRouter } from "@tanstack/react-router";

import { paths } from "../../shared/paths.ts";
import { keyNames } from "./key-words.ts";
import { Keys } from "./Keys.tsx";
import { closeOverlay } from "./overlay-state.ts";

/**
 * The foot of quick search on a computer (UX §6.2): the keys of the list, for the eye only (the list
 * says them itself to a screen reader), and the way to the Search page.
 */
export function QuickSearchFoot() {
  const router = useRouter();
  return (
    <div {...partOf(part.quickSearchFoot)}>
      <span {...partOf(part.quickSearchKeys)} aria-hidden>
        <Keys sequence={keyNames.up} />
        <Keys sequence={keyNames.down} />
        <span>{t("search.foot.move")}</span>
        <Keys sequence={keyNames.enter} />
        <span>{t("search.foot.open")}</span>
        <Keys sequence={keyNames.escape} />
        <span>{t("search.foot.close")}</span>
      </span>
      <Button
        look={buttonLook.quiet}
        onPress={() => {
          router.history.push(paths.search);
          closeOverlay();
        }}
      >
        {t("search.foot.search-page")}
      </Button>
    </div>
  );
}
