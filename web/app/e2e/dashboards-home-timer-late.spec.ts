import { setTimeout as sleep } from "node:timers/promises";

import { paths } from "../src/shared/paths.ts";
import { ada } from "./support/accounts.ts";
import { boxOnScreen, readyMadeTitle } from "./support/dashboards.ts";
import { expect, test } from "./support/fixtures.ts";
import { firstReadOf } from "./support/first-read.ts";
import { apiOf, signIn } from "./support/flows.ts";
import { homeWithTimer, movesAboveTheBar } from "./support/home-boxes.ts";
import { prepareWeb } from "./support/issues.ts";
import { chipOf, scene } from "./support/time-scene.ts";

// The box *My timer* of *Home* when its timer is read after the box (UX §6.4): the box is drawn once, nothing under it
// moves, and what it shows is not cut off by a hold at the height of an earlier read.

test.use({ preparation: { run: prepareWeb } });
test.setTimeout(180_000);

/** How long the read of the timer is slower than the read of the box. */
const SLOW_TIMER_MS = 1500;

test("cfg_03_a_timer_read_after_the_box_is_not_cut_off_and_can_be_pressed", async ({
  page,
  server,
}) => {
  const { admin, issue } = await scene(server);
  await homeWithTimer(admin);
  await signIn(page, ada);
  // The timer is a read of its own, after the read of the box: its chip must not end up cut off under a box that was
  // held at the height the first read gave.
  await page.route("**/api/v1/me/timer", async (route) => {
    await sleep(SLOW_TIMER_MS);
    await route.continue();
  });
  // Nothing moves from the first frame of *Home* until the timer has been read and drawn (UX §6.4).
  expect(await movesAboveTheBar(page, await firstReadOf(page, paths.home))).toEqual([]);
  const box = boxOnScreen(page, await readyMadeTitle(apiOf(page, server), "my-timer"));
  const chip = chipOf(box, issue.key);
  await expect(chip).toBeVisible();
  const content = box.locator('[data-part="dashboard-box.content"]');
  expect(
    await content.evaluate((each) => each.scrollHeight - each.clientHeight),
  ).toBeLessThanOrEqual(1);
  await chip.click({ timeout: 10_000 });
  await admin.dispose();
});
