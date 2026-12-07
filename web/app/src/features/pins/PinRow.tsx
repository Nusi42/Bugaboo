import { iconName, part, partOf, type IconName } from "@bugaboo/ui";
import { useLocation } from "@tanstack/react-router";
import { useRef } from "react";

import { documentAddress } from "../../shared/document-address.ts";
import { projectAddress, savedSearchAddress } from "../../shared/paths.ts";
import { dashboardAddress, howCurrent, placeCurrent } from "../../shared/places.ts";
import { NavLink, type SidebarSectionView } from "../shell/index.ts";
import { PinMenu } from "./PinMenu.tsx";
import { inDocuments, pinKey, pinKind, type Pin } from "./pins.ts";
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

/** The icon of a pin: the icon of what it points to, as the sidebar shows it. */
const pinIcon = {
  project: iconName.projects,
  "saved-search": iconName.search,
  dashboard: iconName.dashboards,
  page: iconName.page,
  file: iconName.file,
  folder: iconName.folder,
} as const satisfies Record<Pin["kind"], IconName>;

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
        current={howCurrent(addressOf(pin), pathname) === placeCurrent.page}
        {...(onNavigate === undefined ? {} : { onNavigate })}
      />
      <span {...partOf(part.pinnedMore)} ref={menuBox}>
        <PinMenu pin={pin} place={place} pins={pins} onUnpinned={onUnpinned} />
      </span>
    </li>
  );
}
