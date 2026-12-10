import { t } from "@bugaboo/messages";
import { ActionMenu, partOf, part, type IconName, type MenuAction } from "@bugaboo/ui";
import { use } from "react";
import { createPortal } from "react-dom";
import { Toolbar } from "react-aria-components";

import { BarMoreButton, PageBarButton, PageBarItem } from "../page-bar/index.ts";
import { BarSlot, useHideAppBar } from "../shell/index.ts";

/** One button of the bar: what it is called, its icon and what it does. */
export interface BarButton {
  readonly id: string;
  readonly label: string;
  readonly icon: IconName;
  readonly onPress: () => void;
}

/**
 * The bar of an open page on a phone (UX §3.3, §4.8): *Edit · Info · Follow · More*, drawn as the bar of an open issue
 * is, in its place under the page; the bar of the app steps aside while it shows. The region names the bar; the row
 * of buttons in it needs no name of its own.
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
      <Toolbar {...partOf(part.pageBar)}>
        {buttons.map((button) => (
          <PageBarButton
            key={button.id}
            icon={button.icon}
            label={button.label}
            onPress={button.onPress}
          />
        ))}
        {actions.length === 0 ? null : (
          <PageBarItem>
            <ActionMenu
              label={t("documents.more")}
              actions={actions}
              cancelLabel={t("common.cancel")}
              trigger={BarMoreButton}
            />
          </PageBarItem>
        )}
      </Toolbar>
    </section>,
    slot,
  );
}
