import { t } from "@bugaboo/messages";

import { projectAddress } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { prepareWeb } from "./support/issues.ts";
import { layoutOf } from "./support/layout.ts";
import { expectStill, landmarkOf, movementWhile } from "./support/movement.ts";
import { pinned, pinProjects, pinsShownAt, project } from "./support/pins-many.ts";
import { inOrder } from "./support/sequence.ts";

// *Pinned* folds to the room the sidebar has left, from the heights of what is drawn (CFG-05, M10-F84): the window is made
// lower and higher again, and the pins fall and grow back to the same number at the same height.

test.use({ preparation: { run: prepareWeb } });

/** The heights the window goes through, down to a low one and up again. */
const HEIGHTS = [1400, 1100, 900, 700, 600, 900, 1400] as const;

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
  const resized = await movementWhile(page, [home], () =>
    inOrder(
      HEIGHTS.map((height) => async () => {
        shown.push(await pinsShownAt(page, height));
      }),
    ),
  );
  expectStill(resized);
  const [tallest = 0, , , , lowest = 0] = shown;
  expect(shown.slice(0, 5)).toEqual(shown.slice(0, 5).toSorted((one, other) => other - one));
  expect(lowest).toBeLessThan(tallest);
  expect(lowest).toBeGreaterThanOrEqual(1);
  // The window grows again and so do the pins: as many as the first time at the same height.
  expect(shown[5]).toBe(shown[2]);
  expect(shown[6]).toBe(shown[0]);
  const section = pinned(page);
  await section.getByRole("button", { name: t("pins.show-all"), exact: true }).click();
  await expect(section.getByRole("link")).toHaveCount(names.length);
});
