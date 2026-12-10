import { iconName, type ActionMenuTriggerProps, type IconName, partOf, part } from "@bugaboo/ui";
import { Button } from "react-aria-components";
import type { ReactNode } from "react";

import { BarPlace } from "../shell/index.ts";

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
