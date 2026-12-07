import { t } from "@bugaboo/messages";
import { ActionMenu, partOf, part, type IconName, type MenuAction } from "@bugaboo/ui";
import { use } from "react";
import { createPortal } from "react-dom";
import { Button, Toolbar } from "react-aria-components";

import { BarMoreButton, BarPlace, BarSlot, useHideAppBar } from "../shell/index.ts";

/** One button of the bar: what it is called, its icon and what it does. */
export interface BarButton {
  readonly id: string;
  readonly label: string;
  readonly icon: IconName;
  readonly onPress: () => void;
}

/**
 * The bar of an open page on a phone (UX §3.3, §4.8): *Edit · Info · Follow · More*, drawn as the bar of an open issue
 * is, in its place under the page; the bar of the app steps aside while it shows.
 */
export function PhoneDocumentBar({
  label,
  buttons,
  actions,
}: {
  /** The name of the bar, for screen readers. */
  readonly label: string;
  readonly buttons: readonly BarButton[];
  readonly actions: readonly MenuAction[];
}) {
  useHideAppBar();
  const slot = use(BarSlot);
  if (slot === null) {
    return null;
  }
  return createPortal(
    <section aria-label={label}>
      <Toolbar {...partOf(part.issueBar)} aria-label={label}>
        {buttons.map((button) => (
          <div key={button.id} {...partOf(part.issueBarItem)}>
            <Button {...partOf(part.bottomBarItem)} onPress={button.onPress}>
              <BarPlace icon={button.icon}>{button.label}</BarPlace>
            </Button>
          </div>
        ))}
        {actions.length === 0 ? null : (
          <div {...partOf(part.issueBarItem)}>
            <ActionMenu
              label={t("documents.more")}
              actions={actions}
              cancelLabel={t("common.cancel")}
              trigger={BarMoreButton}
            />
          </div>
        )}
      </Toolbar>
    </section>,
    slot,
  );
}
