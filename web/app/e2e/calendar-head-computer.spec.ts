import { ada } from "./support/accounts.ts";
import { openCalendar, openProjectCalendar, prepareCalendar } from "./support/calendar.ts";
import { expect, test } from "./support/fixtures.ts";
import { signIn } from "./support/flows.ts";
import { gapUnderHead } from "./support/pane-head.ts";
import { partIn } from "./support/parts.ts";

// The month of the calendar on a computer (PLAN-09, UX §4.16, §6.5): its days scroll in their box, and the row of
// the weekdays stays at the top of the box, right under the head of the pane as it folds, so the last weeks still
// have the names of their columns over them.

test.use({ preparation: { run: prepareCalendar } });

test("plan_09_the_weekdays_stay_over_the_month_when_it_scrolls_to_its_last_week", async ({
  page,
}) => {
  await signIn(page, ada);
  await openCalendar(page);
  const weekdays = partIn(page, "calendar-weekday");
  await expect(weekdays).toHaveCount(7);
  await partIn(page, "calendar-day").last().scrollIntoViewIfNeeded();
  // The first week is out of view; the weekdays are not.
  await expect(partIn(page, "calendar-day").first()).not.toBeInViewport();
  await expect(weekdays.first()).toBeInViewport({ ratio: 1 });
  await expect(weekdays.last()).toBeInViewport({ ratio: 1 });
});

test("plan_09_the_weekdays_stop_right_under_the_folded_head_as_the_month_scrolls", async ({
  page,
}) => {
  await signIn(page, ada);
  await openProjectCalendar(page, "&span=month");
  const weekday = partIn(page, "calendar-weekday").first();
  // Under the whole head first; scrolled to its last week the head folds, and the weekdays go up with it and stop
  // right under it, as the scale of the timeline does: no week of the month stands between them.
  const whole = await gapUnderHead(weekday);
  expect(whole).toBeGreaterThanOrEqual(0);
  await partIn(page, "calendar-day").last().scrollIntoViewIfNeeded();
  // At most as far under it as at the start (stuck, the weekdays stand over the top edge of the grid).
  // The head folds with the scroll a frame after they stick: both are waited for.
  await expect.poll(() => gapUnderHead(weekday)).toBeLessThanOrEqual(whole);
  await expect.poll(() => gapUnderHead(weekday)).toBeGreaterThanOrEqual(0);
});
