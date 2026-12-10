import type { Schema } from "@bugaboo/api-client";
import type { MessageKey } from "@bugaboo/messages";
import { iconName, type IconName } from "@bugaboo/ui";

import { api } from "../../shared/api.ts";
import { documentAddress } from "../../shared/document-address.ts";
import { entryIcon } from "../../shared/entry-icon.ts";
import { projectAddress, savedSearchAddress } from "../../shared/paths.ts";
import { dashboardAddress, isOpenPage } from "../../shared/places.ts";
import { refreshPins } from "../../shared/refresh-pins.ts";

/** The heading of the section *Pinned*, which the sidebar and the sheet *More* are told it by. */
export const pinsHeading = "pins.heading" satisfies MessageKey;

/** What a pin points to, as the server says it. */
export type PinnedKind = Schema<"PinKind">;

/** The words of the kinds a pin can point to. */
export const pinKind = {
  project: "project",
  savedSearch: "saved-search",
  dashboard: "dashboard",
  page: "page",
  file: "file",
  folder: "folder",
} as const satisfies Record<string, PinnedKind>;

/** The kinds that point into the documents of a project: they are named by their address and the project. */
const documentKinds: ReadonlySet<PinnedKind> = new Set([
  pinKind.page,
  pinKind.file,
  pinKind.folder,
]);

/** Whether a kind of pin points into the documents of a project. */
export function inDocuments(kind: PinnedKind): boolean {
  return documentKinds.has(kind);
}

/** A pin as the person sees it. */
export type Pin = Schema<"PinItem">;

/**
 * What a pin or a page names: the kind and the ID of the record, or for a page, a file or a folder its address, with
 * the short name of the project it is in.
 */
export interface PinTarget {
  readonly kind: PinnedKind;
  readonly target: string;
  readonly project?: string;
}

/** What names a pin among the pins of a person: two documents of two projects may have the same address. */
export function pinKey(pin: Pin): string {
  return `${pin.kind}/${inDocuments(pin.kind) ? (pin.short_name ?? "") : ""}/${pin.id}`;
}

/** The pins in the order they stand after the pin at `from` is put at `to`: the order a request names. */
export function movedPins(pins: readonly Pin[], from: number, to: number): readonly PinTarget[] {
  const moved = pins.map((each) => namedPin(each));
  const [taken] = moved.splice(from, 1);
  if (taken !== undefined) {
    moved.splice(to, 0, taken);
  }
  return moved;
}

/** The pin as a request names it. */
export function namedPin(pin: Pin): PinTarget {
  return inDocuments(pin.kind) && typeof pin.short_name === "string"
    ? { kind: pin.kind, target: pin.id, project: pin.short_name }
    : { kind: pin.kind, target: pin.id };
}

/** The pins of the person that they may open, in their order. */
export function usePins() {
  return api.query.useQuery("get", "/api/v1/me/pins");
}

/** Where a pin leads. */
export function pinAddress(pin: Pin): string {
  if (pin.kind === pinKind.project) {
    return projectAddress(pin.short_name ?? pin.id);
  }
  if (inDocuments(pin.kind)) {
    return documentAddress(pin.short_name ?? "", pin.id, pin.name);
  }
  return pin.kind === pinKind.dashboard ? dashboardAddress(pin.id) : savedSearchAddress(pin.id);
}

/**
 * Whether the pin is the page that is open. Only a pin into the documents is: every other pin stands for a thing the
 * sidebar lists in its own place (a project, a saved search, a dashboard), and one place is marked, not two.
 */
export function pinIsOpen(pin: Pin, pathname: string): boolean {
  return inDocuments(pin.kind) && isOpenPage(pinAddress(pin), pathname);
}

/** What to do once the server has answered a turn of a pin. */
export interface TurnThen {
  readonly onSuccess?: () => void;
  readonly onError?: (error: unknown) => void;
}

/** The pin of a project or a saved search and the way to turn it round: *Pin to sidebar* and *Unpin*. */
export function usePinning({ kind, target, project }: PinTarget) {
  const pins = usePins();
  const pin = api.query.useMutation("post", "/api/v1/me/pins", {
    onSuccess: refreshPins,
  });
  const unpin = api.query.useMutation("delete", "/api/v1/me/pins", {
    onSuccess: refreshPins,
  });
  const pinned =
    pins.data?.items.some(
      (item) =>
        item.kind === kind &&
        item.id === target &&
        (project === undefined || item.short_name === project),
    ) === true;
  const named = project === undefined ? { kind, target } : { kind, target, project };
  return {
    /** The pins were read: until they are, `pinned` says nothing. */
    known: pins.isSuccess,
    /** The first read of the pins is on its way; once it has answered or failed, nothing waits for it. */
    reading: pins.isPending,
    pinned,
    pending: pin.isPending || unpin.isPending,
    problem: pin.error ?? unpin.error,
    turn: (then?: TurnThen) => {
      if (pinned) {
        unpin.mutate({ params: { query: named } }, then);
      } else {
        pin.mutate({ body: named }, then);
      }
    },
  };
}

/** Puts the pins in a new order: the pins the person sees, in the order they want them. */
export function useOrderPins() {
  return api.query.useMutation("put", "/api/v1/me/pins/order", {
    onSettled: refreshPins,
  });
}

/** The icon of a pin: the icon of what it points to, as the sidebar shows it. */
export const pinIcon = {
  project: iconName.projects,
  "saved-search": iconName.search,
  dashboard: iconName.dashboards,
  ...entryIcon,
} as const satisfies Record<Pin["kind"], IconName>;
