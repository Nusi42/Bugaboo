import { t } from "@bugaboo/messages";
import { BottomSheet, Button, buttonLook } from "@bugaboo/ui";
import { useLowWindow } from "@bugaboo/ui/layout";
import { useState } from "react";

import { IssueLegend } from "./IssueLegend.tsx";
import { useLegendInTools } from "./use-legend-in-tools.ts";

/**
 * The legend of the colors of the rows where it has room beside the tools, else the *Legend* button: a phone, a list
 * with an issue open beside it, and a low window of a computer (`bp-window-low`), whose room goes to the rows (UX §6.5).
 */
export function LegendWhereRoom({ room }: { readonly room: boolean }) {
  const low = useLowWindow();
  return room && !low ? <IssueLegend /> : <LegendButton />;
}

/** The legend at the end of the row of the view options, where it has room there; it wraps under them as a whole. */
export function LegendInTools({ beside = false }: { readonly beside?: boolean }) {
  return useLegendInTools(beside) ? <IssueLegend /> : null;
}

/**
 * The small *Legend* button where the legend has no room beside the toolbar (a phone, or a list with
 * an issue open beside it): it opens the legend in a sheet from the bottom (UX §4.2, M5 exit D2).
 */
export function LegendButton() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button
        look={buttonLook.quiet}
        onPress={() => {
          setOpen(true);
        }}
      >
        {t("issues.legend-button")}
      </Button>
      <BottomSheet
        isOpen={open}
        onOpenChange={setOpen}
        label={t("issues.legend")}
        closeLabel={t("common.close")}
      >
        <IssueLegend />
      </BottomSheet>
    </>
  );
}
