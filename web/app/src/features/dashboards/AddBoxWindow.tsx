import { boxHeightLeast, gridColumns } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { part, partOf, Window } from "@bugaboo/ui";

import { windowLabels } from "../../shared/window-labels.ts";
import { BoxForm } from "./BoxForm.tsx";
import { boxKind, type AskedBox } from "./dashboards.ts";
import type { GridPlace } from "./grid-layout.ts";
import { ReadyMadeChoice } from "./ReadyMadeChoice.tsx";
import { atEnd, useReadyMadeBoxes } from "./ready-made.ts";

/** A box of your own as its form starts: the first issues of a search, half the grid wide. */
const ownStart: AskedBox = {
  kind: boxKind.searchResults,
  title: "",
  search_text: "",
  column: 0,
  row: 0,
  width: gridColumns / 2,
  height: boxHeightLeast * 2,
};

export interface AddBoxWindowProps {
  readonly isOpen: boolean;
  readonly onClose: () => void;
  /** The places of the boxes the person sees: a new box goes under them. */
  readonly places: readonly GridPlace[];
  readonly pending: boolean;
  readonly onAdd: (box: AskedBox) => void;
}

/**
 * *Add box* (UX §4.10, ADR-0050, decision 4): the ready-made boxes, each with a live preview made by the same read as
 * the box, then a box of your own: one of the six kinds with a search and the options of its kind.
 */
export function AddBoxWindow({ isOpen, onClose, places, pending, onAdd }: AddBoxWindowProps) {
  const ready = useReadyMadeBoxes();
  return (
    <Window
      isOpen={isOpen}
      onOpenChange={(open) => {
        if (!open) {
          onClose();
        }
      }}
      title={t("dashboards.add-box")}
      labels={windowLabels()}
    >
      <div {...partOf(part.addBox)}>
        <section>
          <h3 {...partOf(part.formSectionTitle)}>{t("dashboards.ready-made")}</h3>
          <ul {...partOf(part.addBoxList)}>
            {(ready.data?.boxes ?? []).map((item) => (
              <ReadyMadeChoice
                key={item.which}
                item={item}
                places={places}
                isOpen={isOpen}
                onAdd={onAdd}
              />
            ))}
          </ul>
        </section>
        <section>
          <h3 {...partOf(part.formSectionTitle)}>{t("dashboards.own-box")}</h3>
          <BoxForm
            start={ownStart}
            chooseKind
            submit={t("dashboards.add-the-box")}
            pending={pending}
            onSubmit={(box) => {
              onAdd(atEnd(box, places));
            }}
          />
        </section>
      </div>
    </Window>
  );
}
