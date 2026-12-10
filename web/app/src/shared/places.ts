import type { MessageKey } from "@bugaboo/messages";
import { iconName } from "@bugaboo/ui/icons";

import { organizationPlaces } from "./organization-places.ts";
import { ownPlaces } from "./own-places.ts";
import { filled, partsOfAddress, paths, routeParam, type Path } from "./paths.ts";
import { isAtOrUnder } from "./paths-within.ts";
import type { Permissions } from "./permissions.ts";
import type { Area, PageKind, Place } from "./place.ts";
import { projectPlaces } from "./project-places.ts";

export type { PageKind, Place } from "./place.ts";

/**
 * The address of a dashboard, `/d/<ID>`: its own address, which is shared (ADR-0050, decision 1). It stands with the
 * places, which every page loads, so the sidebar and the pins take it without a file of its own.
 */
export function dashboardAddress(id: string): string {
  return filled(paths.dashboard, routeParam.dashboard, id);
}

/** Every screen of the signed-in app, in the order the menus list them. */
export const places: readonly Place[] = [
  ...ownPlaces,
  ...organizationPlaces,
  ...projectPlaces,
  {
    // An issue is reached from a list, a link or quick search; its address is `/issues/WEB-142`.
    path: paths.issue,
    name: "issues.title",
    icon: iconName.issues,
    parent: paths.home,
    listed: false,
  },
  {
    // The relation map of an issue, `/issues/WEB-142/map`: reached from the issue (*Show relation map*),
    // and seen by whoever sees the issue. It stands under the start page like the issue, because a step
    // above it would need the key of the issue; its own *Back to WEB-142* leads to the issue.
    path: paths.issueMap,
    name: "relation-map.place",
    icon: iconName.issues,
    parent: paths.home,
    listed: false,
  },
  {
    // A run of an AI app, an agent or a change to many issues: reached by its address, `/runs/<id>`.
    path: paths.run,
    name: "runs.place",
    icon: iconName.issues,
    parent: paths.home,
    listed: false,
  },
  {
    // An AI app sends the person here to say *Allow* or *Cancel*; it is reached by that address only.
    path: paths.connect,
    name: "connect.page",
    icon: iconName["access-keys"],
    parent: paths.home,
    listed: false,
  },
  {
    // The guide to AI (COMP-11): linked from the assistant and from *Set up the assistant*.
    path: paths.aiGuide,
    name: "assistant.guide-title",
    icon: iconName.assistant,
    parent: paths.home,
    listed: false,
  },
  {
    // The search over every project, and a saved search: reached from the menu's *Saved searches*.
    path: paths.search,
    name: "search.page.title",
    icon: iconName.search,
    parent: paths.home,
    page: "work",
    listed: false,
  },
  {
    // *Search documents* over every project the person sees (DOC-05).
    path: paths.searchDocuments,
    name: "documents.search-label",
    icon: iconName.search,
    parent: paths.search,
    page: "work",
    listed: true,
  },
  {
    path: paths.savedSearch,
    name: "search.saved-heading",
    icon: iconName.search,
    parent: paths.search,
    listed: false,
  },
  {
    // A dashboard: reached from the menu's *Dashboards*, a pin or its address, `/d/<id>`.
    path: paths.dashboard,
    name: "dashboards.heading",
    icon: iconName.dashboards,
    parent: paths.home,
    page: "work",
    listed: false,
  },
];

/**
 * The screens before sign-in, and the one screen of a person who may only set up a second step: they are not screens
 * of the signed-in app, so `places` does not list them.
 */
export const guestScreens: readonly Path[] = [
  paths.setup,
  paths.signIn,
  paths.secondStep,
  paths.setUpSecondStep,
  paths.signUp,
  paths.invitation,
  paths.eMailChange,
];

/** The screen at an address, if there is one. */
export function placeAt(path: string): Place | undefined {
  return places.find((place) => place.path === path);
}

/** The area of the app the screen at an address is in: its own, or that of the screen it sits under; issues otherwise. */
export function areaAt(pathname: string): Area {
  const open = places.find((place) => partsOfAddress(place.path, pathname) !== undefined);
  const started =
    open === undefined
      ? undefined
      : trailTo(open.path).findLast((place) => place.area !== undefined);
  return started?.area ?? "issues";
}

/**
 * How wide the page at an address is on a computer (UX §3.1): its own kind, or that of the screen it sits under. A start
 * of the app (*Home*, *Notifications*) passes its kind to no screen under it, so an issue stays a reading page.
 */
export function pageKindAt(pathname: string): PageKind | undefined {
  const open = places.find((place) => partsOfAddress(place.path, pathname) !== undefined);
  if (open === undefined) {
    return undefined;
  }
  return trailTo(open.path).findLast(
    (place) => place.page !== undefined && (place === open || place.parent !== null),
  )?.page;
}

/**
 * How a screen is current: as the page that is open (the screen itself or a page under its address, so *My settings*
 * stays marked on its topics), or by the trail (a saved search belongs under *Search*).
 */
export const placeCurrent = { page: "page", trail: "trail" } as const;
export type PlaceCurrent = (typeof placeCurrent)[keyof typeof placeCurrent];

/**
 * Whether the open address is a screen of its own that only shares the start of `path` (*My agents* at `/me/agents`
 * is not a topic of *My settings* at `/me`): a screen deeper in the address that does not belong under `path`.
 */
function isAnotherScreenUnder(path: string, pathname: string): boolean {
  return places.some(
    (other) =>
      other.path.length > path.length &&
      isAtOrUnder(path, other.path) &&
      partsOfAddress(other.path, pathname) !== undefined &&
      !trailTo(other.path).some((place) => place.path === path),
  );
}

/**
 * How the screen at `path` is current at the open address, or not at all. Home is current only at its own address,
 * since every address is under it. A menu marks only the page (one link of a nav is the open page); the bar of a phone,
 * which has no tab for a saved search, marks *Search* by the trail too (UX §3.3).
 */
export function howCurrent(path: string, pathname: string): PlaceCurrent | undefined {
  if (path === paths.home) {
    return pathname === path ? placeCurrent.page : undefined;
  }
  if (isAtOrUnder(path, pathname) && !isAnotherScreenUnder(path, pathname)) {
    return placeCurrent.page;
  }
  const open = places.find((place) => partsOfAddress(place.path, pathname) !== undefined);
  return open !== undefined && trailTo(open.path).some((place) => place.path === path)
    ? placeCurrent.trail
    : undefined;
}

/** Whether the screen at `path` is the page that is open: the one rule of what a menu marks as the place of a link. */
export function isOpenPage(path: string, pathname: string): boolean {
  return howCurrent(path, pathname) === placeCurrent.page;
}

/** The screens a person may open: those that ask for a permission only for people who hold one. */
export function placesFor(held: Permissions): readonly Place[] {
  return places.filter(
    (place) => place.anyOf === undefined || place.anyOf.some((wanted) => held.includes(wanted)),
  );
}

/** Whether a person may open the screen at an address. */
export function mayOpen(path: string, held: Permissions): boolean {
  return placesFor(held).some((place) => place.path === path);
}

/** Where a person is, from the start page down to this screen: `My settings › Appearance`. */
export function trailTo(path: string): readonly Place[] {
  const trail: Place[] = [];
  for (
    let place = placeAt(path);
    place !== undefined;
    place = place.parent === null ? undefined : placeAt(place.parent)
  ) {
    trail.unshift(place);
  }
  return trail;
}

/** One heading of a settings menu with the topics under it. */
export interface TopicGroup {
  readonly heading: MessageKey;
  readonly topics: readonly Place[];
}

/** The topics under a settings screen, grouped by heading in the order they are listed. */
export function topicGroups(parent: Path, held: Permissions): readonly TopicGroup[] {
  const topics = placesFor(held).filter(
    (place) => place.parent === parent && place.group !== undefined,
  );
  const groups: TopicGroup[] = [];
  for (const [heading, group] of Map.groupBy(topics, (place) => place.group)) {
    if (heading !== undefined) {
      groups.push({ heading, topics: group });
    }
  }
  return groups;
}
