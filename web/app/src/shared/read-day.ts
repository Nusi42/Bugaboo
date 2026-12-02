import { t } from "@bugaboo/messages";

import { calendarDay, dayText } from "./format.ts";
import { currentRegion, type Region } from "./region.ts";

const YEAR_DIGITS = 4;

const DAY = /^\d{4}-\d{2}-\d{2}$/u;

/** A day that exists on the calendar: "2026-02-30" does not, and the browser would roll it over. */
export function isCalendarDay(value: string): boolean {
  const moment = new Date(`${value}T00:00:00Z`);
  return (
    DAY.test(value) && !Number.isNaN(moment.getTime()) && moment.toISOString().startsWith(value)
  );
}

/** A day typed with a point, a slash, a hyphen or a space between its parts. */
const TYPED_DAY = /^(\d{1,4})[./\s-]\s*(\d{1,2})[./\s-]\s*(\d{1,4})\.?$/u;

/**
 * A day somebody typed into a day box, as the calendar day (`2026-12-31`), in the order of the
 * person's date format; a year first (`2026-12-31`) is read whatever the format is. `undefined`
 * when it reads as none, also for a day the calendar does not have.
 */
export function readDay(text: string, region: Region = currentRegion()): string | undefined {
  const found = TYPED_DAY.exec(text.trim());
  if (found === null) {
    return undefined;
  }
  const [first = "", second = "", third = ""] = found.slice(1);
  const yearFirst = first.length === YEAR_DIGITS || region.dateFormat === "year-month-day";
  const [year, month, date] =
    yearFirst || region.dateFormat === "device"
      ? [first, second, third]
      : region.dateFormat === "day-month-year"
        ? [third, second, first]
        : [third, first, second];
  const day = calendarDay(Number(year), Number(month), Number(date));
  return year.length <= YEAR_DIGITS && isCalendarDay(day) ? day : undefined;
}

/** What is wrong with what was typed into a box for a day: nothing for an empty box or a day, else how to type one. */
export function dayProblem(typed: string, region: Region): string | undefined {
  return typed.trim() === "" || readDay(typed, region) !== undefined
    ? undefined
    : t("time.entry.not-a-date", { example: dayText("2027-12-31", region) });
}
