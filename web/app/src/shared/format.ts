import {
  msPerDay,
  msPerSecond,
  secondsPerDay,
  secondsPerHour,
  secondsPerMinute,
} from "@bugaboo/api-client";
import { locale, t } from "@bugaboo/messages";

import { currentRegion, numberLocales, type Region } from "./region.ts";

/** The time zone option of `Intl`: left out for `device`, which is the zone of this device. */
export function zoneOf(region: Region): { readonly timeZone?: string } {
  return region.timeZone === "device" ? {} : { timeZone: region.timeZone };
}

/** The clocks of `Intl`: 24 hours and 12 hours. */
const hourCycles = { "24-hour": "h23", "12-hour": "h12" } as const;

/** The clock of this device: what its own language writes a time of day with. */
function deviceHourCycle(): Intl.DateTimeFormatOptions["hourCycle"] {
  return new Intl.DateTimeFormat(undefined, { hour: "numeric" }).resolvedOptions().hourCycle;
}

/**
 * The clock option of `Intl` for the person's *Time of day* (CFG-04). The choice *device* follows
 * the date format: the device's clock while the date format is the device's, 24 hours with any
 * date format the person fixed, as the server writes it.
 */
function clockOf(region: Region): Intl.DateTimeFormatOptions {
  if (region.timeOfDay !== "device") {
    return { hourCycle: hourCycles[region.timeOfDay] };
  }
  const cycle = region.dateFormat === "device" ? deviceHourCycle() : hourCycles["24-hour"];
  return cycle === undefined ? {} : { hourCycle: cycle };
}

const hoursOnAClock = 12;

/** A time of day (`8:05`, `8:05 AM`) on the person's clock: the one writer, with no zero before the hour. */
export function timeOfDayText(
  hour: number,
  minute: number,
  region: Region = currentRegion(),
): string {
  const minutes = twoDigits(minute);
  const cycle = clockOf(region).hourCycle;
  if (cycle !== "h12" && cycle !== "h11") {
    return t("common.time-24", { hour, minute: minutes });
  }
  const onClock = hour % hoursOnAClock === 0 ? hoursOnAClock : hour % hoursOnAClock;
  return t(hour < hoursOnAClock ? "common.time-am" : "common.time-pm", {
    hour: onClock,
    minute: minutes,
  });
}

/** The time of day of a moment (milliseconds since 1970) in the person's zone, on the person's clock. */
function timeOfDayOf(moment: number, region: Region): string {
  const { hour, minute } = clockPartsOf(moment, region);
  return timeOfDayText(hour, minute, region);
}

/**
 * How the device's own date format writes a moment and a date: the date is the same in both, so a
 * column and a chip of one day agree (M5-F137).
 */
const dateStyles = {
  dateTime: { dateStyle: "medium", timeStyle: "short" },
  date: { dateStyle: "medium" },
} as const;

/** A space that does not break the line, and a hyphen that does not (U+00A0, U+2011). */
const SPACE_OF_A_DATE = "\u00A0";
const HYPHEN_OF_A_DATE = "\u2011";

/**
 * Dates and times never wrap in the middle (UX review of M4, A4): a line breaks before a date,
 * not inside it. The spaces and the hyphens of the text become ones that hold it together.
 */
export function unbroken(text: string): string {
  return keepingHyphens(text.replaceAll(" ", SPACE_OF_A_DATE));
}

/** A text that may break at its spaces but never at a hyphen (*With / sub-issues*, never *With sub- / issues*). */
export function keepingHyphens(text: string): string {
  return text.replaceAll("-", HYPHEN_OF_A_DATE);
}

/** The words as they are written for an e-mail or a file, where a space is a space and a hyphen a hyphen. */
export function plainWords(text: string): string {
  return text.replaceAll(SPACE_OF_A_DATE, " ").replaceAll(HYPHEN_OF_A_DATE, "-");
}

/** The clock of a region at a moment, as numbers: the year, the month (1 to 12), the day, and the time on a 24 hour clock. */
export interface ClockParts {
  readonly year: number;
  readonly month: number;
  readonly day: number;
  readonly hour: number;
  readonly minute: number;
  readonly second: number;
}

/** What the clock and the calendar of the region say at a moment (milliseconds since 1970). */
export function clockPartsOf(moment: number, region: Region = currentRegion()): ClockParts {
  const parts = new Intl.DateTimeFormat("en-US", {
    ...zoneOf(region),
    hourCycle: "h23",
    year: "numeric",
    month: "numeric",
    day: "numeric",
    hour: "numeric",
    minute: "numeric",
    second: "numeric",
  }).formatToParts(moment);
  const values = new Map<string, number>();
  for (const found of parts) {
    values.set(found.type, Number(found.value));
  }
  const part = (type: string): number => values.get(type) ?? 0;
  return {
    year: part("year"),
    month: part("month"),
    day: part("day"),
    hour: part("hour"),
    minute: part("minute"),
    second: part("second"),
  };
}

const TWO_DIGITS = 2;
const YEAR_DIGITS = 4;

/** A number of two digits at least, with a nought in front when it has one: `07`. */
export function twoDigits(value: number): string {
  return String(value).padStart(TWO_DIGITS, "0");
}

/** A day on the calendar from its numbers (month 1 to 12), as the server and the date fields write it: `2027-03-01`. */
export function calendarDay(year: number, month: number, day: number): string {
  return `${String(year).padStart(YEAR_DIGITS, "0")}-${twoDigits(month)}-${twoDigits(day)}`;
}

/** A day as numbers in the order the person chose: `31.12.2026`, `12/31/2026` or `2026-12-31`. */
function numeric(moment: number, region: Region): string {
  const clock = clockPartsOf(moment, region);
  const calendar = calendarDay(clock.year, clock.month, clock.day);
  const [year = "", month = "", day = ""] = calendar.split("-");
  if (region.dateFormat === "day-month-year") {
    return `${day}.${month}.${year}`;
  }
  return region.dateFormat === "month-day-year" ? `${month}/${day}/${year}` : calendar;
}

/** The year, month and day of a day the date field wrote (`2027-03-01`). */
export function dayNumbersOf(day: string): readonly [number, number, number] {
  const [year = 0, month = 1, date = 1] = day.split("-").map(Number);
  return [year, month, date];
}

/** The day `days` after a day (`2027-02-28` and 1 give `2027-03-01`). */
export function addDays(day: string, days: number): string {
  const [year, month, date] = dayNumbersOf(day);
  return new Date(Date.UTC(year, month - 1, date + days)).toISOString().slice(0, day.length);
}

/** A moment from the server (ISO 8601 text) as people write it: "Oct 5, 2026, 9:30 AM". */
export function formatDateTime(moment: string, region: Region = currentRegion()): string {
  const date = new Date(moment).getTime();
  if (region.dateFormat === "device") {
    return unbroken(
      new Intl.DateTimeFormat(locale, {
        ...dateStyles.dateTime,
        ...zoneOf(region),
        ...clockOf(region),
      }).format(date),
    );
  }
  return unbroken(`${numeric(date, region)}, ${timeOfDayOf(date, region)}`);
}

/** The time of day of a moment from the server, in the person's time zone and on their clock: "10:42" or "10:42 AM". */
export function formatTime(moment: string, region: Region = currentRegion()): string {
  return unbroken(timeOfDayOf(new Date(moment).getTime(), region));
}

/** A day from the server as people write it: "Oct 5, 2026". */
export function formatDate(moment: string, region: Region = currentRegion()): string {
  const date = new Date(moment).getTime();
  if (region.dateFormat === "device") {
    return unbroken(
      new Intl.DateTimeFormat(locale, { ...dateStyles.date, ...zoneOf(region) }).format(date),
    );
  }
  return unbroken(numeric(date, region));
}

/** A number as people write it: "1,234.5", "1.234,5" or "1 234,5". */
export function formatNumber(value: number, region = currentRegion(), places?: number): string {
  const digits = { minimumFractionDigits: places, maximumFractionDigits: places };
  return new Intl.NumberFormat(numberLocales[region.numberFormat], digits).format(value);
}

/** A day on the calendar ("2026-10-05") as people write it; the time zone never moves it to another day. */
export function formatCalendarDay(day: string, region: Region = currentRegion()): string {
  return formatDate(`${day}T00:00:00Z`, { ...region, timeZone: "UTC" });
}

/** A day with its weekday (`Friday, 12/04/2026`): the one way, in a title, a window, a chart and a note with *Undo*. */
export function weekdayAndDate(day: string, region: Region = currentRegion()): string {
  return t("common.weekday-date", {
    weekday: weekdayName(day, "long"),
    date: formatCalendarDay(day, region),
  });
}

/** A part of a day on the calendar as `Intl` names it in the language of the app. */
function namedPart(day: string, options: Readonly<Intl.DateTimeFormatOptions>): string {
  return new Intl.DateTimeFormat(locale, { ...options, timeZone: "UTC" }).format(
    new Date(`${day}T00:00:00Z`),
  );
}

/** The short or long name of the weekday of a day on the calendar: `Mon`, `Monday`. */
export function weekdayName(day: string, style: "short" | "long"): string {
  return namedPart(day, { weekday: style });
}

/** The short name of the month of a day on the calendar: `Mar`. */
export function monthName(day: string): string {
  return namedPart(day, { month: "short" });
}

/** The month and the year of a day on the calendar: `October 2026`. */
export function monthTitle(day: string): string {
  return namedPart(day, { month: "long", year: "numeric" });
}

/** The number of a day in its month (`2026-10-05` is 5). */
export function dayOfMonth(day: string): number {
  return dayNumbersOf(day)[2];
}

/** The day of a moment (milliseconds since 1970) in the zone of the region, as a date field writes it: `2027-03-01`. */
export function calendarDayOf(moment: number, region: Region = currentRegion()): string {
  return numeric(moment, { ...region, dateFormat: "year-month-day" });
}

/** A day as the person writes it in a box (`31.12.2026`, `12/31/2026`); a date shown on a page is `formatCalendarDay`. */
export function dayText(day: string, region: Region = currentRegion()): string {
  return numeric(Date.parse(`${day}T00:00:00Z`), { ...region, timeZone: "UTC" });
}

/** Whole days from `nowMs` (milliseconds since 1970) to `moment`; negative when the moment has passed. */
export function daysUntil(moment: string, nowMs: number): number {
  return Math.floor((new Date(moment).getTime() - nowMs) / msPerDay);
}

/** The units a span of time is written in, from the longest to the shortest, with their length in seconds. */
const SPAN_UNITS = [
  { unit: "day", seconds: secondsPerDay },
  { unit: "hour", seconds: secondsPerHour },
  { unit: "minute", seconds: secondsPerMinute },
] as const;

/** The longest whole unit that fits in a span of seconds, with how many of it; seconds count as 0 minutes. */
function spanIn(seconds: number): {
  readonly unit: "day" | "hour" | "minute";
  readonly count: number;
} {
  const unit = SPAN_UNITS.find((candidate) => seconds >= candidate.seconds);
  return unit === undefined
    ? { unit: "minute", count: 0 }
    : { unit: unit.unit, count: Math.floor(seconds / unit.seconds) };
}

/** Whole seconds from `moment` (ISO 8601 text) to `nowMs`; never negative (a clock that is a little behind). */
export function secondsSince(moment: string, nowMs: number): number {
  return Math.max(0, Math.floor((nowMs - new Date(moment).getTime()) / msPerSecond));
}

/** How long ago a moment was, as people say it: "2 minutes ago", "yesterday"; "now" for under a minute. */
export function formatAgo(moment: string, nowMs: number): string {
  const { unit, count } = spanIn(secondsSince(moment, nowMs));
  return new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(-count, unit);
}

/** How long since a moment, short, for a line like "since 2 min": "2 min", "3 hr", "1 day". */
export function formatSince(moment: string, nowMs: number): string {
  const { unit, count } = spanIn(secondsSince(moment, nowMs));
  return new Intl.NumberFormat(locale, {
    style: "unit",
    unit,
    unitDisplay: "short",
  }).format(count);
}
