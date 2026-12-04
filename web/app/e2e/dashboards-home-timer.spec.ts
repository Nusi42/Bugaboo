import { t } from "@bugaboo/messages";

import { ada } from "./support/accounts.ts";
import { expectNoOverlap, inEveryLook } from "./support/checks.ts";
import { boxOnScreen, readyMadeTitle } from "./support/dashboards.ts";
import { expect, test } from "./support/fixtures.ts";
import { apiOf, signIn } from "./support/flows.ts";
import { homeTitles, homeWithTimer, openHome, timersOnHome } from "./support/home-boxes.ts";
import { prepareWeb } from "./support/issues.ts";
import { longScene } from "./support/time-scene.ts";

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
