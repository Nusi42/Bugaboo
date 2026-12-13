import { t } from "@bugaboo/messages";
import { Announce, iconName, part, partOf, useHoldWhileReading } from "@bugaboo/ui";
import { useState } from "react";

import { NavButton, SectionFrame, type SidebarSectionView } from "../shell/index.ts";
import { PinRow } from "./PinRow.tsx";
import { pinKey, pinsHeading, usePins } from "./pins.ts";
import { useDrawnPins } from "./shown-pins.ts";
import { useDropPin } from "./use-drop-pin.ts";
import { useFocusAfterUnpin } from "./use-focus-after-unpin.ts";
import { usePinsRoom } from "./use-pins-room.ts";

/** The last row of the list in the sidebar: *Show all pinned*, or *Show fewer* once all are shown. */
function ShowAllRow({
  all,
  narrow,
  onToggle,
}: {
  readonly all: boolean;
  readonly narrow: boolean;
  readonly onToggle: () => void;
}) {
  return (
    <li>
      <NavButton
        icon={all ? iconName.up : iconName.down}
        narrow={narrow}
        label={all ? t("pins.show-fewer") : t("pins.show-all")}
        isExpanded={all}
        onPress={onToggle}
      />
    </li>
  );
}

/**
 * *Pinned* in the sidebar and at the top of *More* (UX §3.1, §3.3, CFG-05): the projects, saved searches, dashboards and
 * the pages, files and folders of documents the person pinned, in their order, each with its icon and its name and,
 * beside it, its menu (also in the sidebar narrowed to icons). A pin is moved by dragging it onto the place of another,
 * or with *Move up* and *Move down*. In the sidebar as many pins show as the room left holds, followed by *Show all
 * pinned*, so it needs no more scrolling than without pins; the sheet *More* shows all. Nothing is shown for a person
 * with no pins, and a pin to something the person no longer sees is not there at all.
 */
export function PinnedSection({ view }: { readonly view: SidebarSectionView }) {
  const { narrow, place } = view;
  const [all, setAll] = useState(false);
  const read = usePins();
  useHoldWhileReading(read.isLoading);
  const items = read.data?.items;
  const pins = items ?? [];
  const { list, unpinning, keepMenu } = useFocusAfterUnpin(items);
  // What a screen reader is told of a move or a refusal is said from here, outside the rows: the old words would stay in a row.
  const [said, tell] = useState<string | null>(null);
  const drop = useDropPin(pins, tell);
  const room = usePinsRoom(list, pins.length, place === "sidebar" && !all);
  const shown = useDrawnPins(pins, { all, room, reporting: place === "sidebar" });
  if (pins.length === 0) {
    return null;
  }
  const folds = place === "sidebar" && (all || room < pins.length);
  return (
    <SectionFrame heading={pinsHeading} view={view}>
      <ul {...partOf(part.sidebarList)} ref={list}>
        {shown.map((pin, at) => (
          <PinRow
            key={pinKey(pin)}
            pin={pin}
            place={at}
            pins={pins}
            view={view}
            menuBox={keepMenu(pinKey(pin))}
            onUnpinned={() => {
              unpinning(pins, at);
            }}
            onDropped={drop}
            tell={tell}
          />
        ))}
        {folds ? (
          <ShowAllRow
            all={all}
            narrow={narrow}
            onToggle={() => {
              setAll(!all);
            }}
          />
        ) : null}
      </ul>
      {said === null ? null : <Announce>{said}</Announce>}
    </SectionFrame>
  );
}
