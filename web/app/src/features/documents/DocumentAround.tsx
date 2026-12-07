import { t } from "@bugaboo/messages";
import { iconName, partOf, part, useLayout, type MenuAction } from "@bugaboo/ui";

import type { DocumentShown } from "./documents.ts";
import { InfoBehindButton } from "./InfoBehindButton.tsx";
import { InfoSide } from "./InfoSide.tsx";
import { PhoneDocumentBar } from "./PhoneDocumentBar.tsx";

export interface DocumentAroundProps {
  readonly item: DocumentShown;
  /** The menu of the document, for the bar of a phone. */
  readonly actions: readonly MenuAction[];
  /** Whether *Info* is open on a tablet or a phone. */
  readonly info: boolean;
  readonly onInfo: (open: boolean) => void;
}

/**
 * What stands around an open document (UX §4.8, §3.3): its side beside it on a computer; behind *Info* on a tablet and a
 * phone, where a phone has the bar of the page too.
 */
export function DocumentAround({ item, actions, info, onInfo }: DocumentAroundProps) {
  const layout = useLayout();
  const label = t("documents.info-of", { name: item.name });
  if (layout === "computer") {
    return (
      <aside {...partOf(part.documentsSide)} aria-label={label}>
        <InfoSide item={item} />
      </aside>
    );
  }
  return (
    <>
      <InfoBehindButton item={item} open={info} onOpenChange={onInfo} />
      {layout === "phone" ? (
        <PhoneDocumentBar
          label={label}
          buttons={[
            {
              id: "info",
              label: t("documents.info"),
              icon: iconName.info,
              onPress: () => {
                onInfo(true);
              },
            },
          ]}
          actions={actions}
        />
      ) : null}
    </>
  );
}
