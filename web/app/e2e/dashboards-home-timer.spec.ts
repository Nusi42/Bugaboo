import { setTimeout as sleep } from "node:timers/promises";

import { t } from "@bugaboo/messages";

import { ada } from "./support/accounts.ts";
import { expectNoOverlap, inEveryLook } from "./support/checks.ts";
import { boxOnScreen, readyMadeTitle } from "./support/dashboards.ts";
import { expect, test } from "./support/fixtures.ts";
import { apiOf, signIn } from "./support/flows.ts";
import { homeTitles, homeWithTimer, openHome, timersOnHome } from "./support/home-boxes.ts";
import { prepareWeb } from "./support/issues.ts";
import { chipOf, longScene, scene } from "./support/time-scene.ts";

// The box *My timer* of *Home* (ADR-0050, decision 6): a computer shows the timer in its sidebar, so its *Home* starts
// without the box; a phone has no sidebar and starts with it; a *Home* that has the box keeps it on every device.
// What a box holds stays inside its own columns (UX §4.10): the box, half the width of the grid, with the long warning
// of a timer that has run longer than a work day and its buttons, is drawn over nothing beside it, in the four themes,
// on a computer and a phone.

test.use({ preparation: { run: prepareWeb } });
test.setTimeout(180_000);

test("cfg_03_home_starts_without_my_timer_on_a_computer_and_with_it_on_a_phone", async ({
  page,
  server,
}) => {
  await signIn(page, ada);
  const api = apiOf(page, server);
  const [timerTitle, dueTitle, openTitle] = [
    await readyMadeTitle(api, "my-timer"),
    await readyMadeTitle(api, "due-soon"),
    await readyMadeTitle(api, "my-open-issues"),
  ];
  await openHome(page);
  await expect(boxOnScreen(page, dueTitle)).toBeVisible();
  const timers = timersOnHome(page, timerTitle);
  await expect(boxOnScreen(page, timerTitle)).toHaveCount(timers.length);
  await expect.poll(() => homeTitles(api)).toEqual([...timers, dueTitle, openTitle]);
});

test("cfg_03_the_warning_of_a_long_timer_stays_inside_its_box_on_home", async ({
  page,
  server,
}) => {
  const { admin, issue, reset, dispose } = await longScene(server);
  // A *Home* that has the box keeps it, on a computer too.
  await homeWithTimer(admin);
  await signIn(page, ada);
  await openHome(page);
  const timer = boxOnScreen(page, await readyMadeTitle(apiOf(page, server), "my-timer"));
  await expect(timer).toContainText(t("time.timer.runs-long-on", { issue: issue.key }));
  await inEveryLook(page, async () => {
    await expectNoOverlap(page);
  });
  await reset();
  await dispose();
});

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
  await openHome(page);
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
