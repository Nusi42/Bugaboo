import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { apiOf } from "./flows.ts";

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
