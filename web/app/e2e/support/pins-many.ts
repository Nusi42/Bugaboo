import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { apiOf } from "./flows.ts";
import { nothingWrong, partLandmark, wrongIn, type Movement, type Wrong } from "./movement.ts";

// The scene of the tests of pins (CFG-05): projects made inside the project WEB of the tests of issues and pinned.

/** The project the server of the tests has, as its page and its pins call it. */
export const project = { shortName: "WEB", name: "Website" } as const;

/** The section of the sidebar. */
export function pinned(page: Pick<Page, "getByRole">) {
  return page.getByRole("region", { name: t("pins.heading") });
}

/**
 * Makes `count` projects inside one project (the tree of the sidebar shows only the top, so the sidebar stays as low as
 * it is) and pins them, through the API; their names in the order of the pins.
 */
export async function pinProjects(
  page: Page,
  count: number,
  tag: string,
  server: Parameters<typeof apiOf>[1],
): Promise<readonly string[]> {
  const api = apiOf(page, server);
  // What an earlier test of this file left pinned would stand before the new pins.
  const left = dataOf(await api.client.GET("/api/v1/me/pins"));
  await Promise.all(
    left.items.map((pin) =>
      api.client.DELETE("/api/v1/me/pins", {
        params: { query: { kind: pin.kind, target: pin.id } },
      }),
    ),
  );
  const projects = dataOf(
    await api.client.GET("/api/v1/projects", { params: { query: { limit: 100 } } }),
  );
  const top = projects.items.find((each) => each.short_name === project.shortName)?.id ?? "";
  const names = Array.from({ length: count }, (_, number) => `${tag} part ${number + 1}`);
  const made = await Promise.all(
    names.map(async (name, number) =>
      dataOf(
        await api.client.POST("/api/v1/projects/{project}/sub-projects", {
          params: { path: { project: top } },
          body: { short_name: `${tag}${number + 1}`, name },
        }),
      ),
    ),
  );
  await Promise.all(
    made.map((part) =>
      api.client.POST("/api/v1/me/pins", { body: { kind: "project", target: part.id } }),
    ),
  );
  const pins = dataOf(await api.client.GET("/api/v1/me/pins"));
  const mine = new Set(made.map((each) => each.id));
  return pins.items.filter((pin) => mine.has(pin.id)).map((pin) => pin.name);
}

/**
 * Moves the pin called `name` up with the keyboard, from its menu (the typed way of a drag): the menu is opened with
 * *Enter*, and *Move up* is chosen with it.
 */
export async function movePinUp(page: Page, name: string): Promise<void> {
  const more = pinned(page).getByRole("button", { name: t("pins.menu", { name }) });
  await more.focus();
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: t("pins.up"), exact: true }).focus();
  await page.keyboard.press("Enter");
}

/**
 * Makes the window `height` px high, waits until the number of pins in the sidebar has settled (the same a moment
 * later) and says it.
 */
export async function pinsShownAt(page: Page, height: number): Promise<number> {
  const links = pinned(page).getByRole("link");
  await page.setViewportSize({ width: 1280, height });
  await expect
    .poll(async () => {
      const first = await links.count();
      await page.waitForTimeout(100);
      return first === (await links.count());
    })
    .toBe(true);
  return links.count();
}

/** Pins the project WEB itself, through the API. */
export async function pinWebProject(
  page: Page,
  server: Parameters<typeof apiOf>[1],
): Promise<void> {
  const api = apiOf(page, server);
  const projects = dataOf(
    await api.client.GET("/api/v1/projects", { params: { query: { limit: 100 } } }),
  );
  const top = projects.items.find((each) => each.short_name === project.shortName)?.id ?? "";
  await api.client.POST("/api/v1/me/pins", { body: { kind: "project", target: top } });
}

/** The top of the menu (the links above the sections) and its foot (the bottom group): the landmarks of a resize. */
export const menuTop = partLandmark("menu top", "sidebar.list");
export const menuFoot = partLandmark("menu foot", "sidebar.bottom");

/** The parts at the foot of the sidebar: they stand at the bottom of the window, so they go with it when it is resized. */
const FOOT = new Set(["sidebar.bottom", "sidebar.person"]);

/** Whether a source of a layout shift is the foot of the menu or a link in it. */
function isFoot(source: Wrong["shifts"][number]["sources"][number]): boolean {
  return FOOT.has(source.part) || source.within.includes(menuFoot.name);
}

/** Whether a source is a link under the pins that the folding of the pins moves: a link outside the top and the foot. */
function isUnderPins(source: Wrong["shifts"][number]["sources"][number]): boolean {
  return (
    source.part === "nav-item" &&
    !source.within.includes(menuTop.name) &&
    !source.within.includes(menuFoot.name)
  );
}

/**
 * Fails unless the screen stood still while the window was resized by one step (UX §6.4), by the rule of `expectStill`,
 * except that the foot of the menu goes with the bottom of the window. Where the step changed how many pins show
 * (`folded`), the links under the pins move as well; the top of the menu never does.
 */
export function expectStillWhileResized(movement: Movement, folded: boolean): void {
  const wrong = wrongIn(movement, {});
  const shifts = wrong.shifts.filter(
    (shift) => !shift.sources.every((source) => isFoot(source) || (folded && isUnderPins(source))),
  );
  const moved = wrong.moved.filter((part) => part.name !== menuFoot.name);
  expect(
    { ...wrong, moved, shifts },
    "what moved, shifted, went away, flashed or scrolled",
  ).toEqual(nothingWrong);
}

/** Pins a page of the project WEB by its address, through the API. */
export async function pinProjectPage(
  page: Page,
  server: Parameters<typeof apiOf>[1],
  address: string,
): Promise<void> {
  await apiOf(page, server).client.POST("/api/v1/me/pins", {
    body: { kind: "page", target: address, project: project.shortName },
  });
}

/** How a case sets the menu: the window height, and whether the page narrows the menu itself (the documents do). */
export interface CurrentCase {
  readonly height?: number;
  readonly narrowsItself: boolean;
}

/**
 * Goes to the address and expects exactly one marked item in the menu. A page that narrows the menu itself has no
 * *Narrow the menu* to press: the menu is checked as it stands. Any other page is checked wide and then narrowed.
 */
export async function expectOneCurrent(
  page: Page,
  address: string,
  { height = 1000, narrowsItself }: CurrentCase,
): Promise<void> {
  await page.setViewportSize({ width: 1280, height });
  await page.goto(address);
  const menu = page.getByRole("navigation", { name: t("shell.menu") });
  const narrow = page.getByRole("button", { name: t("shell.narrow"), exact: true });
  await expect(menu.getByRole("link", { name: t("nav.home"), exact: true })).toBeVisible();
  await expect(menu.locator("[aria-current]")).toHaveCount(1);
  if (narrowsItself) {
    await expect(menu).toHaveAttribute("data-variant", /narrow/u);
    await expect(narrow).toHaveCount(0);
    return;
  }
  await narrow.click();
  await expect(page.getByRole("button", { name: t("shell.widen"), exact: true })).toBeVisible();
  await expect(menu.locator("[aria-current]")).toHaveCount(1);
}

/** The menu of a tablet is a drawer, wide: opens it on the page that is open and expects exactly one marked item. */
export async function expectOneCurrentInDrawer(page: Page, address: string): Promise<void> {
  await page.goto(address);
  await page.getByRole("button", { name: t("shell.menu-button"), exact: true }).click();
  const menu = page.getByRole("navigation", { name: t("shell.menu") });
  await expect(menu.getByRole("link", { name: t("documents.nav"), exact: true })).toBeVisible();
  await expect(menu.locator("[aria-current]")).toHaveCount(1);
}

/**
 * In a window 600 px high the pin of the open page stands last and is folded away: the page is marked once, as its
 * project (the Documents of the project when the menu is wide, the icon of the project when it is narrowed).
 */
export async function expectFoldedPinPageMarked(page: Page, address: string): Promise<void> {
  await page.setViewportSize({ width: 1280, height: 600 });
  await page.goto(address);
  const menu = page.getByRole("navigation", { name: t("shell.menu") });
  await expect(
    pinned(page).getByRole("button", { name: t("pins.show-all"), exact: true }),
  ).toBeVisible();
  await expect(pinned(page).getByRole("link", { name: "Handbook" })).toHaveCount(0);
  await expect(menu.locator("[aria-current]")).toHaveCount(1);
  // The documents narrow the menu: the icon of the project is the marked item, not a pin that is folded away.
  await expect(menu.locator("[aria-current]")).toHaveAccessibleName(/Website/u);
}

/** Puts the pin of the page of the project WEB last among the pins, through the API. */
export async function putPagePinLast(
  page: Page,
  server: Parameters<typeof apiOf>[1],
  address: string,
): Promise<void> {
  const api = apiOf(page, server);
  const pins = dataOf(await api.client.GET("/api/v1/me/pins"));
  const named = pins.items.map((pin) =>
    pin.kind === "page"
      ? { kind: pin.kind, target: pin.id, project: project.shortName }
      : { kind: pin.kind, target: pin.id },
  );
  const ordered = named.toSorted(
    (one: Readonly<{ target: string }>, other: Readonly<{ target: string }>) =>
      Number(one.target === address) - Number(other.target === address),
  );
  await api.client.PUT("/api/v1/me/pins/order", { body: { pins: ordered } });
}
