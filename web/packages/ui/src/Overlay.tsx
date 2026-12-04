import { useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { Dialog, DialogTrigger, OverlayTriggerStateContext, Popover } from "react-aria-components";

import { Button } from "./Button.tsx";
import { useLayout } from "./layout.ts";
import { partOf } from "./parts.ts";
import { OverlayLayer } from "./OverlayLayer.tsx";
import { overlayEdge, type OverlayEdge } from "./props.ts";
import { part } from "./tokens.ts";

export interface OverlayProps {
  readonly isOpen: boolean;
  readonly onOpenChange: (isOpen: boolean) => void;
  /** The name of what opens, for screen readers: "Quick search", "Main menu". */
  readonly label: string;
  /**
   * Where it opens from: the `bottom` edge (a sheet on a phone), the `start` edge (the menu of a
   * tablet), the `top` edge, or over the middle (the default).
   */
  readonly from?: OverlayEdge;
  readonly children: ReactNode;
}

/** The dialog of an overlay: it starts at its top, where the title is, however the focus moved inside it as it opened. */
function Content({ label, children }: { readonly label: string; readonly children: ReactNode }) {
  const dialog = useRef<HTMLElement>(null);
  useEffect(() => {
    const frame = requestAnimationFrame(() => {
      dialog.current?.scrollTo({ top: 0 });
    });
    return () => {
      cancelAnimationFrame(frame);
    };
  }, []);
  return (
    <Dialog ref={dialog} aria-label={label} {...partOf(part.overlayDialog)}>
      {children}
    </Dialog>
  );
}

/**
 * Something that opens over the page and takes the focus: the menu of a tablet, the sheets of a
 * phone (they replace small pop-ups, UX §3.3), quick search and the list of shortcuts. The focus
 * stays inside, Esc and a press outside close it, and the focus goes back to where it was.
 */
export function Overlay({
  isOpen,
  onOpenChange,
  label,
  from = overlayEdge.center,
  children,
}: OverlayProps) {
  return (
    <OverlayLayer isOpen={isOpen} onOpenChange={onOpenChange} from={from} isDismissable>
      <Content label={label}>{children}</Content>
    </OverlayLayer>
  );
}

export interface PickOverlayProps {
  /** The name of what opens, for screen readers; on a phone it is the title of the sheet too. */
  readonly label: string;
  /** The title of the sheet of a phone when it is more than the name: words with an ID in the code font. */
  readonly heading?: ReactNode;
  /** The word of the button that closes the sheet of a phone without choosing: *Cancel*. */
  readonly cancelLabel?: string;
  /** What opens: it is given the way to close it again (a choice made, an action done). */
  readonly children: (close: () => void) => ReactNode;
  /** The button that opens it; it gets what to do when it is pressed (nothing on a computer). */
  readonly renderTrigger: (onOpen?: () => void) => ReactNode;
}

/** Where it opens on a computer: under its button, from the start edge (a word of React Aria). */
const below = "bottom start";

/** What the popover of a computer holds: it closes the popover, which the trigger above it keeps the state of. */
function InPopover({ children }: { readonly children: PickOverlayProps["children"] }) {
  const state = useContext(OverlayTriggerStateContext);
  return children(() => {
    state?.close();
  });
}

/**
 * A button and what opens from it over the page, taking nothing of the room of what it stands in
 * (UX §6.4): on a computer a box under the button; on a phone a sheet from the bottom with its
 * title and *Cancel* (UX §3.3). The focus moves inside, Esc closes it and the focus goes back to the
 * button. A list of actions (`ActionOverlay`) and the search of a project are both made with it.
 */
export function PickOverlay({
  label,
  heading,
  cancelLabel,
  children,
  renderTrigger,
}: PickOverlayProps) {
  const phone = useLayout() === "phone";
  const [open, setOpen] = useState(false);
  if (!phone) {
    return (
      <DialogTrigger>
        {renderTrigger()}
        <Popover placement={below} {...partOf(part.popover)}>
          <Dialog aria-label={label} {...partOf(part.overlayDialog)}>
            <InPopover>{children}</InPopover>
          </Dialog>
        </Popover>
      </DialogTrigger>
    );
  }
  const close = (): void => {
    setOpen(false);
  };
  return (
    <>
      {renderTrigger(() => {
        setOpen(true);
      })}
      <Overlay isOpen={open} onOpenChange={setOpen} label={label} from={overlayEdge.bottom}>
        <div {...partOf(part.actionSheet)}>
          <p {...partOf(part.actionMenuTitle)}>{heading ?? label}</p>
          {children(close)}
          {cancelLabel === undefined ? null : (
            <Button wide onPress={close}>
              {cancelLabel}
            </Button>
          )}
        </div>
      </Overlay>
    </>
  );
}
