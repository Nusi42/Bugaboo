import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { dayText } from "../../src/shared/format.ts";
import { chooseChangeDay, dayOf, dragToDay, itemOf, movedTo } from "./calendar-places.ts";
import {
  chainKey,
  changeAs,
  dayOfPerson,
  good,
  type Instance,
  lea,
  releaseDateOf,
  views,
  withoutATimer,
} from "./demo-m10-common.ts";
import { signIn } from "./flows.ts";
import { layoutOf } from "./layout.ts";
import { addDays } from "./person-day.ts";
import { datesAs } from "./timeline-api.ts";

// Step 4 of the exit demo of M10 (`m10-exit-demo.spec.ts`): release *2.4* stands on its day, *Change
// due date …* moves an issue of *Website* to the next Friday and *Undo* takes it back, and Lea drags it
// there on the month of the calendar, which *Undo* takes back too.

/** The issue the step moves: WEB-140, *Design the new sign-in page*. */
const moved = chainKey(140);

/** The day of the week of Friday, as `Date` counts it. */
const FRIDAY = 5;
/** The days of a week: the next Friday is one of the seven days after today. */
const WEEK_DAYS = 7;

/** The next Friday after `today`. */
function nextFriday(today: string): string {
  const days = Array.from({ length: WEEK_DAYS }, (_, at) => addDays(today, at + 1));
  return days.find((day) => new Date(`${day}T12:00:00Z`).getUTCDay() === FRIDAY) ?? "";
}

/** The months a year has. */
const YEAR_MONTHS = 12;

/** The month of a day (`2027-01-14`) as a count of months. */
function monthOf(day: string): number {
  return (
    Number(day.slice(0, "2027".length)) * YEAR_MONTHS +
    Number(day.slice("2027-".length, "2027-01".length))
  );
}

/** How many months `day` lies before the month of `today`; none when it is in it or later. */
function monthsBack(today: string, day: string): number {
  return Math.max(0, monthOf(today) - monthOf(day));
}

/**
 * Shows the month `times` months before the one shown, with *Earlier* pressed from the keyboard: while it has the
 * focus of the keyboard the head of the page stays whole, with the name of the month, as the days scroll.
 */
async function earlier(page: Page, times: number): Promise<void> {
  if (times > 0) {
    await page.getByRole("button", { name: t("calendar.earlier"), exact: true }).press("Enter");
    await earlier(page, times - 1);
  }
}

/**
 * Release *2.4* stands on its day as a mark: the month of its day is shown first (it lies some days
 * before the end of the sample, so it can fall into the month before today's), then today's again.
 */
async function releaseStandsOnItsDay(page: Page, server: Instance, today: string): Promise<void> {
  const [released] = views.releases;
  const name = released?.name ?? "";
  const back = monthsBack(today, await releaseDateOf(server, name));
  await earlier(page, back);
  const mark = page.getByRole("link", { name: t("calendar.release-on", { name }) });
  await mark.scrollIntoViewIfNeeded();
  await expect(mark).toBeInViewport();
  // The month the mark is in stands over the days.
  await expect(page.locator("[data-part~='calendar-title']")).toBeInViewport({ ratio: 1 });
  await good(page, "04-release-2-4-on-its-day");
  if (back > 0) {
    // With the mark scrolled into view, a day stands over *Today*; the key reaches it all the same.
    await page.getByRole("button", { name: t("calendar.today"), exact: true }).press("Enter");
    await expect(itemOf(page, moved)).toBeVisible();
  }
}

/** Opens the issues of *Website* as a calendar: a month on a computer, the days to come on a phone. */
async function openTheCalendar(page: Page): Promise<void> {
  // An empty search: the page of a project otherwise opens with the last search the person made there.
  await page.goto(`/p/${views.project}/issues?s=&show=calendar&span=month`);
  await expect(itemOf(page, moved)).toBeVisible();
}

/** *Change due date …* from the menu of the issue, with the day typed into its box. */
async function changeTheDay(
  page: Page,
  day: string,
  region: Parameters<typeof dayText>[1],
): Promise<void> {
  await chooseChangeDay(page, moved);
  const window = page.getByRole("dialog", {
    name: t("calendar.change-title", { key: moved, field: t("calendar.due-date") }),
  });
  await window.getByLabel(t("issue-field.due-date")).fill(dayText(day, region));
  // The window with the day typed into it: the keyboard's way to the same change as the drag.
  await good(page, "04-change-due-date");
  await window.getByRole("button", { name: t("calendar.save-day") }).click();
  await expect(window).toBeHidden();
}

/**
 * Step 4: Lea drags an issue across the calendar. The sample gives no issue of *Website* a due date,
 * so WEB-140 is given today first, as a person sets it on the issue page.
 */
export async function leaDragsAnIssueAcrossTheCalendar(
  page: Page,
  server: Instance,
): Promise<void> {
  // Lea writes dates as her *Region* says, and her today is that of her time zone.
  const { region, today } = await dayOfPerson(server, lea());
  const friday = nextFriday(today);
  await changeAs(server, lea(), moved, { due_date: today });
  const due = async () => (await datesAs(server, lea(), moved)).due;
  await withoutATimer(server, lea());
  await signIn(page, lea());
  await openTheCalendar(page);
  if (layoutOf(page) === "computer") {
    await releaseStandsOnItsDay(page, server, today);
    // *Change due date …* first, while no note of *Undo* stands under its window; *Undo* takes it back.
    await changeTheDay(page, friday, region);
    await expect.poll(due).toBe(friday);
    await page.getByRole("button", { name: t("common.undo"), exact: true }).click();
    await expect.poll(due).toBe(today);
    await dragToDay(page, moved, dayOf(page, friday, region));
    // The note writes the day the way Lea's *Region* writes a date.
    await expect(
      page.getByText(movedTo(moved, friday, t("calendar.due-date"), region)),
    ).toBeVisible();
    await expect.poll(due).toBe(friday);
    await expect(dayOf(page, friday, region).getByText(moved, { exact: true })).toBeVisible();
    await good(page, "04-the-issue-moved-to-friday");
    await page.getByRole("button", { name: t("common.undo"), exact: true }).click();
    await expect.poll(due).toBe(today);
    return;
  }
  // A phone never drags: *Change due date …* is its way.
  await changeTheDay(page, friday, region);
  await expect.poll(due).toBe(friday);
}
