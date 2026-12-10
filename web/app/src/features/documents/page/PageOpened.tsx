import { t } from "@bugaboo/messages";
import { iconName } from "@bugaboo/ui";

import type { DocumentShown } from "../documents.ts";
import { OpenedFrame } from "../OpenedFrame.tsx";
import type { BarButton } from "../PhoneDocumentBar.tsx";
import { PageActions } from "./PageActions.tsx";
import { PageBody } from "./PageBody.tsx";
import { useAskToSave } from "./use-ask-to-save.tsx";
import { usePageText, type PageText } from "./use-page-text.ts";

/**
 * The buttons of the bar of a phone for a page: *Edit* while it is read; *Save* in its place while it is edited, and
 * *Cancel* in the place of *Follow* (`end`).
 */
function useBarOf(
  item: DocumentShown,
  page: PageText,
): { readonly start: readonly BarButton[]; readonly end: readonly BarButton[] } {
  const askToSave = useAskToSave(item, page);
  const { text } = page;
  if (!item.may_change) {
    return { start: [], end: [] };
  }
  return text.phase.kind === "reading"
    ? {
        start: [
          { id: "edit", label: t("documents.edit"), icon: iconName.edit, onPress: text.open },
        ],
        end: [],
      }
    : {
        start: [{ id: "save", label: t("common.save"), icon: iconName.check, onPress: askToSave }],
        end: [
          { id: "cancel", label: t("common.cancel"), icon: iconName.close, onPress: text.cancel },
        ],
      };
}

/** An open page (UX §4.8): read and edited in one place, with *Edit*, or *Save* and *Cancel*, on the bar of a phone. */
export function PageOpened({ item }: { readonly item: DocumentShown }) {
  const page = usePageText(item);
  const bar = useBarOf(item, page);
  const editing = page.text.phase.kind !== "reading";
  return (
    <OpenedFrame
      item={item}
      actions={<PageActions item={item} page={page} />}
      body={<PageBody item={item} page={page} />}
      bar={bar.start}
      editing={editing}
      barEnd={bar.end}
    />
  );
}
