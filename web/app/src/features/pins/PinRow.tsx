import { part, partOf } from "@bugaboo/ui";
import { useLocation } from "@tanstack/react-router";
import { useRef } from "react";

import { NavLink, type SidebarSectionView } from "../shell/index.ts";
import { PinMenu } from "./PinMenu.tsx";
import { pinAddress, pinIcon, pinIsOpen, pinKey, type Pin } from "./pins.ts";
import { usePinDrag } from "./use-pin-drag.ts";

/** One pin: its link with its icon and, beside it, its menu (not in the sidebar narrowed to icons). */
export function PinRow({
  pin,
  place,
  pins,
  view,
  menuBox,
  onUnpinned,
  onDropped,
  tell,
}: {
  readonly pin: Pin;
  readonly place: number;
  readonly pins: readonly Pin[];
  readonly view: SidebarSectionView;
  readonly menuBox: (element: HTMLElement | null) => void;
  readonly onUnpinned: () => void;
  /** Another pin was dropped on this one: the key of the dragged pin and the place it is dropped on. */
  readonly onDropped: (dragged: string, to: number) => void;
  /** Says words to a screen reader, from the one place of the section. */
  readonly tell: (words: string) => void;
}) {
  // A pinned page that is open is marked here and not as the project's *Documents*: the most specific address wins.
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
        href={pinAddress(pin)}
        current={pinIsOpen(pin, pathname)}
        {...(onNavigate === undefined ? {} : { onNavigate })}
      />
      <span {...partOf(part.pinnedMore)} ref={menuBox}>
        <PinMenu pin={pin} place={place} pins={pins} onUnpinned={onUnpinned} tell={tell} />
      </span>
    </li>
  );
}
