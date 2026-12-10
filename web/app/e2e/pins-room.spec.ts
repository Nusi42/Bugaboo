import { t } from "@bugaboo/messages";

import { projectAddress } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareWeb } from "./support/issues.ts";
import { layoutOf } from "./support/layout.ts";
import { landmarkOf, movementWhile } from "./support/movement.ts";
import {
  expectStillWhileResized,
  menuFoot,
  menuTop,
  pinned,
  pinProjects,
  pinsShownAt,
  project,
} from "./support/pins-many.ts";
import { inOrder } from "./support/sequence.ts";

// *Pinned* folds to the room the sidebar has left, from the heights of what is drawn (CFG-05, M10-F84): the window is made
// lower and higher again, and the pins fall and grow back to the same number at the same height.

test.use({ preparation: { run: prepareWeb } });

/** The heights the window goes down through while the menu keeps its tall form, then the low ones, then up again. */
const TALL = [1400, 1100, 900, 800] as const;
const LOW = [700, 600] as const;
const BACK = [800, 900, 1400] as const;
/** The heights the window grows through once its menu has the tall form again. */
const GROWN = BACK.slice(1);

test("cfg_05 pinned folds to the room left in a window 600 px high", async ({ page, server }) => {
  test.skip(layoutOf(page) === "phone", "the sidebar is a computer's");
  await signIn(page, ada);
  const names = await pinProjects(page, 24, "FOLD", server);
  await page.setViewportSize({ width: 1280, height: 1400 });
  await page.goto(projectAddress(project.shortName));
  const menu = page.getByRole("navigation", { name: t("shell.menu") });
  // What is above the pins in the sidebar stands still while the window is made lower and higher again.
  const home = await landmarkOf(
    menu.getByRole("link", { name: t("nav.home"), exact: true }),
    "menu-home",
  );
  const shown: number[] = [];
  const at = (height: number) => async (): Promise<void> => {
    shown.push(await pinsShownAt(page, height));
  };
  // Each step of the window is measured on its own, while the menu keeps its tall form (below 720 px it takes its low
  // form): the top of the menu stands still and nothing scrolls. The links under the pins move only in a step that
  // changed how many pins show; the foot of the menu goes with the bottom of the window.
  const step = async (height: number): Promise<void> => {
    const before = shown.at(-1);
    const movement = await movementWhile(page, [home, menuTop, menuFoot], at(height));
    expectStillWhileResized(movement, shown.at(-1) !== before);
  };
  await at(TALL[0])();
  await inOrder(TALL.slice(1).map((height) => () => step(height)));
  await inOrder([...LOW, BACK[0]].map((height) => at(height)));
  // And the same on the way back up: from the tall form at 800 px to 1400 px.
  await inOrder(GROWN.map((height) => () => step(height)));
  const [tallest = 0, , , , , lowest = 0] = shown;
  expect(shown.slice(0, 6)).toEqual(shown.slice(0, 6).toSorted((one, other) => other - one));
  expect(lowest).toBeLessThan(tallest);
  expect(lowest).toBeGreaterThanOrEqual(1);
  // The window grows again and so do the pins: as many as the first time at the same height.
  expect(shown.slice(6)).toEqual([shown[3], shown[2], shown[0]]);
  // What is folded stays reachable: *Show all pinned* in the low window shows every pin.
  await pinsShownAt(page, 600);
  const section = pinned(page);
  await section.getByRole("button", { name: t("pins.show-all"), exact: true }).click();
  await expect(section.getByRole("link")).toHaveCount(names.length);
});
