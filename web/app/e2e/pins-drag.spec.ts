import { t } from "@bugaboo/messages";
import { expect } from "@playwright/test";

import { projectAddress } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { letGoOn, takeUp } from "./support/hand-drag.ts";
import { prepareWeb } from "./support/issues.ts";
import { layoutOf } from "./support/layout.ts";
import { pinned, pinProjects, project } from "./support/pins-many.ts";

// A pin is moved by drag, and by the keyboard as the same move (CFG-05, M10-F80, TEST-A11Y).

test.use({ preparation: { run: prepareWeb } });

test("cfg_05 pins are moved by drag and by move up", async ({ page, server }) => {
  test.skip(layoutOf(page) === "phone", "the sheet More has its own way");
  await signIn(page, ada);
  const [first = "", second = ""] = await pinProjects(page, 2, "DRAG", server);
  await page.setViewportSize({ width: 1280, height: 1400 });
  await page.goto(projectAddress(project.shortName));
  const section = pinned(page);
  const links = section.getByRole("link");
  await expect(links.first()).toHaveAccessibleName(first);
  // The second pin is taken with the pointer and let go on the first: it takes its place.
  await takeUp(page, links.nth(1));
  await letGoOn(page, links.first());
  await expect(links.first()).toHaveAccessibleName(second);
  await expect(links.nth(1)).toHaveAccessibleName(first);
  // *Move down* in the menu, the typed way, puts them back.
  await section.getByRole("button", { name: t("pins.menu", { name: second }) }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: t("pins.down"), exact: true }).focus();
  await page.keyboard.press("Enter");
  await expect(links.first()).toHaveAccessibleName(first);
});
