/**
 * Times of day and weeks as the timesheet types and draws them: the reader of a time of day typed
 * into a cell of the work day, the moment a time of day on a day in a zone is, and the seven days
 * of a person's week. Dates, their weekdays and their months are written in `format.ts` only (TXT-DATES).
 */
import { msPerDay, secondsPerDay, secondsPerHour, secondsPerMinute } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";

import { addDays, calendarDayOf, clockPartsOf, dayNumbersOf, timeOfDayText } from "./format.ts";
import { currentRegion, deviceTimeZone, type FirstDay, type Region } from "./region.ts";

const minutesPerHour = 60;
const hoursPerDay = 24;
const hoursPerHalfDay = 12;
const daysPerWeek = 7;
const msPerMinute = 60_000;

/**
 * `8`, `17`, `8:05`, `8.05`, `16h30`, `805`, `0805`, `5:15 pm`, `5.15 p.m.`: hours, then optional minutes
 * (with a colon, a point, an `h` or nothing between), then optional am or pm.
 */
const CLOCK = /^(\d{1,2})(?:[:.h]?(\d{2}))?\s*(?:([ap])\.?m\.?)?$/iu;

/**
 * A time of day a person typed, as minutes after midnight, or `undefined` when it reads as none.
 * Both clocks are read whatever the person's *Time of day* is: somebody who chose 24 hours may type
 * `5 pm`, and somebody who chose 12 hours may type `17:15`.
 */
export function readClock(text: string): number | undefined {
  const typed = text.trim();
  const found = CLOCK.exec(typed);
  if (found === null) {
    return undefined;
  }
  const hour = Number(found[1]);
  const minute = found[2] === undefined ? 0 : Number(found[2]);
  const half = found[3] === undefined ? undefined : `${found[3].toLowerCase()}m`;
  if (minute >= minutesPerHour) {
    return undefined;
  }
  if (half === undefined) {
    return hour < hoursPerDay ? hour * minutesPerHour + minute : undefined;
  }
  if (hour < 1 || hour > hoursPerHalfDay) {
    return undefined;
  }
  const hours = (hour % hoursPerHalfDay) + (half === "pm" ? hoursPerHalfDay : 0);
  return hours * minutesPerHour + minute;
}

/**
 * A time of day for a sentence that shows what to type (`8:30`, or `8:30 AM` for a person on the
 * 12-hour clock): the example is written on the person's own clock.
 */
export function exampleClock(hour: number, minute: number): string {
  return timeOfDayText(hour, minute, currentRegion());
}

/** The zone a person's day is counted in: `device` is the zone of this device. */
export function zoneNameOf(timeZone: string): string {
  return timeZone === "device" ? deviceTimeZone() : timeZone;
}

/**
 * A time zone as people read it: the place first, with spaces for the underscores of its name, and the
 * part of the world after it (*Sao Paulo (America)*); a zone without one (*UTC*) as it is.
 */
export function zoneLabel(zone: string): string {
  const parts = zone.replaceAll("_", " ").split("/");
  const place = parts.pop() ?? zone;
  return parts.length === 0 ? place : t("setting.ui.zone-name", { place, area: parts.join("/") });
}

/** The region `clockPartsOf` needs when only the zone matters. */
const zoneRegion = {
  timeZone: "UTC",
  dateFormat: "year-month-day",
  timeOfDay: "24-hour",
  numberFormat: "point",
  firstDay: "monday",
} as const;

/**
 * The zone a day with no record yet starts in, as the server decides it (`zone_for` of
 * `working_hours::change`): the zone the person chose, else the one of the device. A person who
 * chose UTC is counted as having chosen none, because UTC is also where nothing is chosen.
 */
export function zoneOfNewDay(timeZone: string, device: string = deviceTimeZone()): string {
  return timeZone === "device" || timeZone === "UTC" ? device : timeZone;
}

/**
 * The date of today for the person: the day the server starts their work day on, in the zone of
 * their region (`zoneOfNewDay`). The one "today" of the sidebar, the timesheet, *Add time* and
 * *Change start time*.
 */
export function personToday(region: Region, now: number): string {
  return calendarDayOf(now, { ...region, timeZone: zoneOfNewDay(region.timeZone) });
}

/**
 * The moment (UTC, RFC 3339) when the clock of `timeZone` shows `minutes` after midnight on `day`.
 * A time the clocks skip (the hour of the change to summer time) is the moment after the jump.
 */
export function momentOfClock(day: string, minutes: number, timeZone: string): string {
  const zone = { timeZone: zoneNameOf(timeZone) };
  const [year, month, date] = dayNumbersOf(day);
  const wanted = Date.UTC(year, month - 1, date, 0, minutes);
  let guess = wanted;
  // The offset of the zone at the guess moves the guess; a second round settles it across a change.
  for (let round = 0; round < 2; round += 1) {
    const clock = clockPartsOf(guess, { ...zoneRegion, ...zone });
    const shown = Date.UTC(clock.year, clock.month - 1, clock.day, clock.hour, clock.minute);
    guess += wanted - shown;
  }
  return new Date(guess).toISOString();
}

/** The minutes after midnight that the clock of `timeZone` shows at `moment`. */
export function clockMinutesOf(moment: string, timeZone: string): number {
  const clock = clockPartsOf(new Date(moment).getTime(), {
    ...zoneRegion,
    timeZone: zoneNameOf(timeZone),
  });
  return clock.hour * minutesPerHour + clock.minute;
}

/** The weekday number (0 for Sunday) of a day on the calendar. */
function weekdayOf(day: string): number {
  const [year, month, date] = dayNumbersOf(day);
  return new Date(Date.UTC(year, month - 1, date)).getUTCDay();
}

/** The weekday each first day of the week is (0 for Sunday); *device* counts from Monday, like the server. */
const firstWeekday: Readonly<Record<FirstDay, number>> = {
  device: 1,
  monday: 1,
  sunday: 0,
  saturday: 6,
};

/** The first day of the week that `day` is in. */
export function weekFirstOf(day: string, firstDay: FirstDay): string {
  const back = (weekdayOf(day) - firstWeekday[firstDay] + daysPerWeek) % daysPerWeek;
  return addDays(day, -back);
}

/** The seven days of the week that starts on `first`. */
export function weekDaysOf(first: string): readonly string[] {
  return Array.from({ length: daysPerWeek }, (_, at) => addDays(first, at));
}

/** The minutes between two moments, rounded to whole minutes. */
export function minutesBetween(from: string, to: string): number {
  return Math.round((new Date(to).getTime() - new Date(from).getTime()) / msPerMinute);
}

/** How many days `day` is after `first` (`2027-03-01` and `2027-03-03` give 2; before it, fewer than 0). */
export function daysBetween(first: string, day: string): number {
  const [fromYear, fromMonth, fromDate] = dayNumbersOf(first);
  const [year, month, date] = dayNumbersOf(day);
  return Math.round(
    (Date.UTC(year, month - 1, date) - Date.UTC(fromYear, fromMonth - 1, fromDate)) / msPerDay,
  );
}

/** The first day of the month `months` after the month of a day on the calendar (`2027-03-14`, 1: `2027-04-01`). */
export function monthsLater(day: string, months: number): string {
  const [year, month] = dayNumbersOf(day);
  return new Date(Date.UTC(year, month - 1 + months, 1)).toISOString().slice(0, day.length);
}

/** The weekdays of a weekend (Saturday and Sunday), by their numbers (0 for Sunday). */
const weekendDays: ReadonlySet<number> = new Set([0, 6]);

/** Whether a day on the calendar is a Saturday or a Sunday, which the timeline shades. */
export function isWeekend(day: string): boolean {
  return weekendDays.has(weekdayOf(day));
}

/** A number of seconds split into whole days, hours and minutes. */
export function splitUptime(seconds: number): {
  readonly days: number;
  readonly hours: number;
  readonly minutes: number;
} {
  return {
    days: Math.floor(seconds / secondsPerDay),
    hours: Math.floor((seconds % secondsPerDay) / secondsPerHour),
    minutes: Math.floor((seconds % secondsPerHour) / secondsPerMinute),
  };
}
