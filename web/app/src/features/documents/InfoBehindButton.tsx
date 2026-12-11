import { t } from "@bugaboo/messages";
import { BottomSheet, Overlay, overlayEdge, useLayout } from "@bugaboo/ui";
import type { ReactNode } from "react";

import type { DocumentShown } from "./documents.ts";
import { InfoSide } from "./InfoSide.tsx";

export interface InfoBehindButtonProps {
  readonly item: DocumentShown;
  readonly open: boolean;
  readonly onOpenChange: (open: boolean) => void;
  /** What stands above the parts: *Follow*. */
  readonly top: ReactNode;
}

/**
 * The side of a document on a tablet and a phone (UX §3.3, §4.8): behind *Info*, over the page, so the page does not
 * move; a sheet from the bottom on a phone, a panel from the side on a tablet.
 */
export function InfoBehindButton({ item, open, onOpenChange, top }: InfoBehindButtonProps) {
  const phone = useLayout() === "phone";
  const label = t("documents.info-of", { name: item.name });
  return phone ? (
    <BottomSheet
      isOpen={open}
      onOpenChange={onOpenChange}
      label={label}
      title={t("documents.info")}
      closeLabel={t("common.close")}
      tall
    >
      <InfoSide item={item} top={top} />
    </BottomSheet>
  ) : (
    <Overlay isOpen={open} onOpenChange={onOpenChange} label={label} from={overlayEdge.end}>
      <InfoSide item={item} top={top} />
    </Overlay>
  );
}
