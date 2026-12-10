import {
  Icon,
  iconName,
  type ActionMenuTriggerProps,
  type IconName,
  partOf,
  part,
} from "@bugaboo/ui";
import { Button } from "react-aria-components";
import type { ReactNode } from "react";

import { Count } from "./Count.tsx";

export interface BarPlaceProps {
  readonly icon: IconName;
  /** A number after the icon, such as the notifications not read yet. */
  readonly count?: string | undefined;
  /** The words of the place; the icon is drawn above them. */
  readonly children: ReactNode;
}

/**
 * The inside of a place of a bar of a phone (UX §3.3): the icon with its words under it. The words
 * come first in the page, so a screen reader says *Notifications 3*; the icon is drawn above them.
 * The bar of the app and the bar of an open issue draw their places with it.
 */
export function BarPlace({ icon, count, children }: BarPlaceProps) {
  return (
    <>
      <span {...partOf(part.bottomBarLabel)}>{children}</span>
      <span {...partOf(part.bottomBarIcon)}>
        <Icon name={icon} />
        <Count count={count} look={partOf(part.bottomBarCount)} />
      </span>
    </>
  );
}

/** The place of a bar of a phone that opens *More* of what is open (an issue, a page). */
export function BarMoreButton({ label, onOpen }: ActionMenuTriggerProps) {
  return (
    <Button {...partOf(part.bottomBarItem)} {...(onOpen === undefined ? {} : { onPress: onOpen })}>
      <BarPlace icon={iconName.more}>{label}</BarPlace>
    </Button>
  );
}

/** A place of the bar of an open issue or page on a phone, which shares the width of the bar with the others. */
export function PageBarItem({ children }: { readonly children: ReactNode }) {
  return <div {...partOf(part.pageBarItem)}>{children}</div>;
}

/** A button of the bar of an open issue or page on a phone: its icon over its words (*Edit*, *Status*). */
export function PageBarButton({
  icon,
  label,
  onPress,
}: {
  readonly icon: IconName;
  readonly label: string;
  readonly onPress: () => void;
}) {
  return (
    <PageBarItem>
      <Button {...partOf(part.bottomBarItem)} onPress={onPress}>
        <BarPlace icon={icon}>{label}</BarPlace>
      </Button>
    </PageBarItem>
  );
}
