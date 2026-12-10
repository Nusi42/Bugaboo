import { part, partOf } from "@bugaboo/ui";
import { useLocation } from "@tanstack/react-router";
import { useRef } from "react";

import { documentAddress } from "../../shared/document-address.ts";
import { projectAddress, savedSearchAddress } from "../../shared/paths.ts";
import { dashboardAddress, howCurrent, placeCurrent } from "../../shared/places.ts";
import { NavLink, type SidebarSectionView } from "../shell/index.ts";
import { PinMenu } from "./PinMenu.tsx";
import { inDocuments, pinIcon, pinKey, pinKind, type Pin } from "./pins.ts";
import { usePinDrag } from "./use-pin-drag.ts";

/** Where a pin leads. */
function addressOf(pin: Pin): string {
  if (pin.kind === pinKind.project) {
    return projectAddress(pin.short_name ?? pin.id);
  }
  if (inDocuments(pin.kind)) {
    return documentAddress(pin.short_name ?? "", pin.id, pin.name);
  }
  return pin.kind === pinKind.dashboard ? dashboardAddress(pin.id) : savedSearchAddress(pin.id);
}

/** One pin: its link with its icon and, beside it, its menu (not in the sidebar narrowed to icons). */
export function PinRow({
  pin,
  place,
  pins,
  view,
  menuBox,
  onUnpinned,
  onDropped,
}: {
  readonly pin: Pin;
  readonly place: number;
  readonly pins: readonly Pin[];
  readonly view: SidebarSectionView;
  readonly menuBox: (element: HTMLElement | null) => void;
  readonly onUnpinned: () => void;
  /** Another pin was dropped on this one: the key of the dragged pin and the place it is dropped on. */
  readonly onDropped: (dragged: string, to: number) => void;
}) {
  // Only a pin into the documents is marked current: every other pin stands for a thing the sidebar lists in its own
  // place (a project, a saved search, a dashboard), and one place is marked, not two.
  const { pathname } = useLocation();
  const { narrow, onNavigate } = view;
  const row = useRef<HTMLLIElement>(null);
  const drag = usePinDrag({ row, key: pinKey(pin), place, onDropped });
  return (
    <li
      ref={row}
      {...partOf(part.pinnedRow, {
        variants: [narrow && "narrow"],
        states: [drag.dragging && "dragging", drag.over && "over"],
      })}
      {...drag.props}
    >
      <NavLink
        icon={pinIcon[pin.kind]}
        label={pin.name}
        narrow={narrow}
        href={addressOf(pin)}
        current={
          inDocuments(pin.kind) && howCurrent(addressOf(pin), pathname) === placeCurrent.page
        }
        {...(onNavigate === undefined ? {} : { onNavigate })}
      />
      <span {...partOf(part.pinnedMore)} ref={menuBox}>
        <PinMenu pin={pin} place={place} pins={pins} onUnpinned={onUnpinned} />
      </span>
    </li>
  );
}
