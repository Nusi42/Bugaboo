import { t } from "@bugaboo/messages";
import { iconName } from "@bugaboo/ui";

import type { DocumentShown } from "../documents.ts";
import { OpenedFrame } from "../OpenedFrame.tsx";
import { PageActions } from "./PageActions.tsx";
import { PageBody } from "./PageBody.tsx";
import { usePageText } from "./use-page-text.ts";

/** An open page (UX §4.8): read and edited in one place, with *Edit* on the bar of a phone. */
export function PageOpened({ item }: { readonly item: DocumentShown }) {
  const page = usePageText(item);
  const reading = page.text.phase.kind === "reading";
  return (
    <OpenedFrame
      item={item}
      actions={<PageActions item={item} page={page} />}
      body={<PageBody item={item} page={page} />}
      bar={
        item.may_change && reading
          ? [
              {
                id: "edit",
                label: t("documents.edit"),
                icon: iconName.edit,
                onPress: page.text.open,
              },
            ]
          : []
      }
    />
  );
}
