import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { projectAddress } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareWeb } from "./support/issues.ts";
import { layoutOf } from "./support/layout.ts";
import { movePinUp, pinned, pinProjects, project } from "./support/pins-many.ts";

// Pinned navigation (CFG-05, M10 WP-09): the section *Pinned* of the sidebar, its place first in *More* on a phone, the
// fold after eight pins in a window 600 px high (M5-F150) and the keyboard's way to the order of the pins.

test.use({ preparation: { run: prepareWeb } });

/** Pins the project from its page. */
async function pinFromThePage(page: Page): Promise<void> {
  await signIn(page, ada);
  await page.goto(projectAddress(project.shortName));
  await page.getByRole("button", { name: t("pins.pin"), exact: true }).click();
  await expect(page.getByRole("button", { name: t("pins.unpin"), exact: true })).toBeVisible();
}

test("cfg_05_pinned_stands_in_the_sidebar_and_first_in_more_on_a_phone", async ({ page }) => {
  test.skip(layoutOf(page) === "phone", "the phone has its own test");
  await pinFromThePage(page);
  await expect(pinned(page).getByRole("link", { name: project.name, exact: true })).toBeVisible();
  // Taking the pin off takes the section away.
  await page.getByRole("button", { name: t("pins.unpin"), exact: true }).click();
  await expect(pinned(page)).toHaveCount(0);
});

test("cfg_05_pinned_is_the_first_group_of_more_on_a_phone", async ({ page }) => {
  test.skip(layoutOf(page) !== "phone", "only a phone has the sheet More");
  await pinFromThePage(page);
  await page.getByRole("button", { name: t("shell.more"), exact: true }).click();
  const sheet = page.getByRole("dialog", { name: t("shell.more") });
  await expect(sheet.getByRole("heading", { level: 3 }).first()).toHaveText(t("pins.heading"));
  await expect(sheet.getByRole("link", { name: project.name, exact: true })).toBeVisible();
});

test("cfg_05_a_pin_is_moved_by_the_keyboard_as_by_drag", async ({ page, server }) => {
  test.skip(layoutOf(page) === "phone", "the menu of a pin is a computer's");
  await signIn(page, ada);
  const [first = "", second = ""] = await pinProjects(page, 2, "MOVE", server);
  await page.setViewportSize({ width: 1280, height: 1400 });
  await page.goto(projectAddress(project.shortName));
  const section = pinned(page);
  await movePinUp(page, second);
  const links = section.getByRole("link");
  await expect(links.first()).toHaveAccessibleName(second);
  await expect(links.nth(1)).toHaveAccessibleName(first);
});

test("cfg_05 the narrow sidebar gives each pin its menu", async ({ page, server }) => {
  test.skip(layoutOf(page) !== "computer", "only a computer narrows the sidebar");
  await signIn(page, ada);
  const [first = "", second = ""] = await pinProjects(page, 2, "NARROW", server);
  await page.setViewportSize({ width: 1280, height: 1400 });
  await page.goto(projectAddress(project.shortName));
  await page.getByRole("button", { name: t("shell.narrow"), exact: true }).click();
  const section = pinned(page);
  await movePinUp(page, second);
  const links = section.getByRole("link");
  await expect(links.first()).toHaveAccessibleName(second);
  await expect(links.nth(1)).toHaveAccessibleName(first);
});

test("cfg_05_unpin_from_the_menu_puts_the_focus_on_the_menu_of_the_next_pin", async ({
  page,
  server,
}) => {
  test.skip(layoutOf(page) === "phone", "the menu of a pin is a computer's");
  await signIn(page, ada);
  const [first = "", second = ""] = await pinProjects(page, 2, "FOCUS", server);
  await page.setViewportSize({ width: 1280, height: 1400 });
  await page.goto(projectAddress(project.shortName));
  const section = pinned(page);
  const more = section.getByRole("button", { name: t("pins.menu", { name: first }) });
  await more.focus();
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: t("pins.unpin"), exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(
    section.getByRole("button", { name: t("pins.menu", { name: second }) }),
  ).toBeFocused();
});
