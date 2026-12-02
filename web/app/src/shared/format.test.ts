import { t } from "@bugaboo/messages";
import { afterEach, describe, expect, it } from "vitest";

import {
  calendarDay,
  clockPartsOf,
  daysUntil,
  formatAgo,
  formatCalendarDay,
  formatDate,
  formatDateTime,
  formatNumber,
  formatSince,
  formatTime,
  dayText,
  plainWords,
  timeOfDayText,
  monthTitle,
  weekdayAndDate,
  weekdayName,
} from "./format.ts";
import { splitUptime } from "./clock.ts";
import { isCalendarDay, readDay } from "./read-day.ts";
import { deviceRegion, setRegion, type Region } from "./region.ts";

describe("ops_08 formatting for the status page", () => {
  it("splits an uptime into days, hours and minutes", () => {
    expect(splitUptime(0)).toEqual({ days: 0, hours: 0, minutes: 0 });
    expect(splitUptime(59)).toEqual({ days: 0, hours: 0, minutes: 0 });
    expect(splitUptime(3 * 86_400 + 4 * 3600 + 5 * 60 + 6)).toEqual({
      days: 3,
      hours: 4,
      minutes: 5,
    });
  });

  it("counts whole days until a moment, and goes negative after it", () => {
    const now = Date.parse("2026-10-05T12:00:00Z");
    expect(daysUntil("2026-10-15T12:00:00Z", now)).toBe(10);
    expect(daysUntil("2026-10-15T11:59:59Z", now)).toBe(9);
    expect(daysUntil("2026-10-04T12:00:00Z", now)).toBe(-1);
  });

  it("writes a day the way people say it", () => {
    expect(formatDate("2026-10-05T12:00:00Z")).toBe("Oct\u00A05,\u00A02026");
  });
});

describe("iss_17 how long ago something happened", () => {
  const now = Date.parse("2026-10-05T12:00:00Z");

  it("says minutes, hours and days ago, and now for under a minute", () => {
    expect(formatAgo("2026-10-05T11:58:00Z", now)).toBe("2 minutes ago");
    expect(formatAgo("2026-10-05T11:59:30Z", now)).toBe("this minute");
    expect(formatAgo("2026-10-05T09:00:00Z", now)).toBe("3 hours ago");
    expect(formatAgo("2026-10-03T12:00:00Z", now)).toBe("2 days ago");
    expect(formatAgo("2026-10-05T12:00:05Z", now)).toBe("this minute");
  });

  it("writes a short span for a line like since 2 min", () => {
    expect(formatSince("2026-10-05T11:58:00Z", now)).toBe("2 min");
    expect(formatSince("2026-10-05T09:00:00Z", now)).toBe("3 hr");
  });
});

describe("ux_a4 a date or a time never wraps", () => {
  const regions = ["year-month-day", "day-month-year", "month-day-year", "device"] as const;
  const region = (dateFormat: (typeof regions)[number]): Region => ({
    ...deviceRegion,
    dateFormat,
    timeZone: "UTC",
  });

  it("holds every moment together with spaces and hyphens that do not break", () => {
    for (const dateFormat of regions) {
      const text = [
        formatDateTime("2026-10-18T01:16:00Z", region(dateFormat)),
        formatDate("2026-10-18T01:16:00Z", region(dateFormat)),
        formatTime("2026-10-18T13:16:00Z", region(dateFormat)),
      ];
      for (const each of text) {
        expect(each).not.toMatch(/[ -]/u);
      }
    }
  });

  it("keeps the numbers as they were", () => {
    expect(formatDateTime("2026-10-18T01:16:00Z", region("year-month-day"))).toBe(
      "2026\u201110\u201118,\u00A01:16",
    );
  });
});

/** The time of day of 13:16 UTC for a region, with plain spaces. */
function at(region: Partial<Region>): string {
  return plainWords(
    formatTime("2026-10-18T13:16:00Z", { ...deviceRegion, timeZone: "UTC", ...region }),
  );
}

/** 13:16 on the clock of 12 hours. */
const twelve = /^1:16\sPM$/u;

/** 13:16 on the clock of this device. */
function onTheDevicesClock(): RegExp {
  const device = new Intl.DateTimeFormat(undefined, { hour: "numeric" }).resolvedOptions();
  return device.hourCycle === "h23" || device.hourCycle === "h24" ? /^13:16$/u : twelve;
}

describe("cfg_04_the_time_of_day_follows_the_region_and_its_default_follows_the_date_format", () => {
  it("starts every fixed date format on 24 hours", () => {
    for (const dateFormat of ["year-month-day", "day-month-year", "month-day-year"] as const) {
      expect(at({ dateFormat })).toBe("13:16");
    }
  });

  it("writes the clock the person chose, whatever the date format", () => {
    expect(at({ dateFormat: "day-month-year", timeOfDay: "12-hour" })).toMatch(twelve);
    expect(at({ dateFormat: "device", timeOfDay: "24-hour" })).toBe("13:16");
  });

  it("takes the clock of the device with the date format of the device", () => {
    expect(at({ dateFormat: "device" })).toMatch(onTheDevicesClock());
  });

  it("writes the date and the time together on one clock", () => {
    const german: Region = {
      ...deviceRegion,
      timeZone: "Europe/Berlin",
      dateFormat: "day-month-year",
    };
    expect(plainWords(formatDateTime("2026-10-18T13:16:00Z", german))).toBe("18.10.2026, 15:16");
  });
});

describe("the clock and the calendar of a region", () => {
  const berlin: Region = { ...deviceRegion, timeZone: "Europe/Berlin" };

  it("say the numbers at a moment, on a 24 hour clock, with summer time", () => {
    expect(clockPartsOf(Date.parse("2027-03-01T22:30:05Z"), berlin)).toEqual({
      year: 2027,
      month: 3,
      day: 1,
      hour: 23,
      minute: 30,
      second: 5,
    });
    expect(clockPartsOf(Date.parse("2027-03-30T22:00:00Z"), berlin)).toMatchObject({
      day: 31,
      hour: 0,
    });
  });

  it("know a day on the calendar from text that only looks like one", () => {
    expect(isCalendarDay("2028-02-29")).toBe(true);
    expect(isCalendarDay("2027-02-29")).toBe(false);
    expect(isCalendarDay("2027-2-1")).toBe(false);
  });
});

describe("cfg_04 every number on a page is written the person's way (M5 exit F-A5)", () => {
  afterEach(() => {
    setRegion(deviceRegion);
  });

  it.each(["point", "comma", "space"] as const)(
    "writes the numbers of the texts like the group count beside them (%s)",
    (numberFormat) => {
      setRegion({ ...deviceRegion, numberFormat });
      const line = t("issues.count-line", { total: 1069, scope: "Website", shown: 1007 });
      expect(line).toContain(formatNumber(1069));
      expect(line).toContain(formatNumber(1007));
      expect(t("issues.count", { count: 1069 })).toContain(formatNumber(1069));
    },
  );

  it("keeps the English plural whatever the numbers look like", () => {
    setRegion({ ...deviceRegion, numberFormat: "space" });
    expect(t("issues.count", { count: 0 })).toBe(`${formatNumber(0)} issues found`);
    expect(t("issues.count", { count: 1 })).toBe(`${formatNumber(1)} issue found`);
  });
});

describe("txt_dates a day typed into a box is read in the person's date format", () => {
  const german: Region = { ...deviceRegion, dateFormat: "day-month-year" };
  const american: Region = { ...deviceRegion, dateFormat: "month-day-year" };
  const iso: Region = { ...deviceRegion, dateFormat: "year-month-day" };

  it("writes a day the way the person chose", () => {
    expect(dayText("2026-11-06", german)).toBe("06.11.2026");
    expect(dayText("2026-11-06", american)).toBe("11/06/2026");
    expect(dayText("2026-11-06", iso)).toBe("2026-11-06");
  });

  it.each([
    ["6.11.2026", german, "2026-11-06"],
    ["06.11.2026", german, "2026-11-06"],
    ["11/6/2026", american, "2026-11-06"],
    ["2026-11-06", american, "2026-11-06"],
    ["2026-11-06", german, "2026-11-06"],
    ["  6 11 2026 ", german, "2026-11-06"],
  ])("reads %s in the order of the format", (typed, region, day) => {
    expect(readDay(typed, region)).toBe(day);
  });

  it.each(["", "31.02.2026", "13/40/2026", "soon", "6.11.", "6.11.20266"])(
    "does not read %j",
    (typed) => {
      expect(readDay(typed, german)).toBeUndefined();
    },
  );
});

describe("txt_dates a time of day has no zero in front of its hour", () => {
  const hours24: Region = { ...deviceRegion, dateFormat: "year-month-day", timeOfDay: "24-hour" };
  const hours12: Region = { ...deviceRegion, timeOfDay: "12-hour" };

  it("writes 8:05, never 08:05", () => {
    expect(timeOfDayText(8, 5, hours24)).toBe("8:05");
    expect(timeOfDayText(0, 0, hours24)).toBe("0:00");
    expect(timeOfDayText(17, 15, hours24)).toBe("17:15");
    expect(timeOfDayText(8, 5, hours12)).toBe("8:05 AM");
    expect(timeOfDayText(0, 5, hours12)).toBe("12:05 AM");
    expect(timeOfDayText(12, 0, hours12)).toBe("12:00 PM");
    expect(timeOfDayText(23, 59, hours12)).toBe("11:59 PM");
  });
});

describe("txt_dates a date is written one way: alone, with its weekday, with a time of day", () => {
  const american: Region = { ...deviceRegion, timeZone: "UTC", dateFormat: "month-day-year" };
  const regions: readonly Region[] = [
    { ...deviceRegion, timeZone: "UTC" },
    american,
    { ...deviceRegion, timeZone: "UTC", dateFormat: "day-month-year" },
    { ...deviceRegion, timeZone: "UTC", dateFormat: "year-month-day" },
  ];

  afterEach(() => {
    setRegion(deviceRegion);
  });

  it("writes the day of a moment as the same day on the calendar", () => {
    for (const region of regions) {
      expect(formatDate("2026-12-04T10:00:00Z", region)).toBe(
        formatCalendarDay("2026-12-04", region),
      );
    }
  });

  it("writes a day with its weekday around the same date, also in a note that a day moved", () => {
    for (const region of regions) {
      expect(weekdayAndDate("2026-12-04", region)).toBe(
        `Friday, ${formatCalendarDay("2026-12-04", region)}`,
      );
    }
    expect(weekdayAndDate("2026-12-04", american)).toBe("Friday, 12/04/2026");
  });

  it("writes a moment as the same date with its time of day", () => {
    for (const region of regions) {
      expect(formatDateTime("2026-12-04T10:00:00Z", region)).toContain(
        formatCalendarDay("2026-12-04", region),
      );
    }
  });

  it("follows the region the person has now when none is given", () => {
    setRegion({ ...deviceRegion, dateFormat: "day-month-year" });
    expect(weekdayAndDate("2026-12-04")).toBe("Friday, 04.12.2026");
    expect(formatCalendarDay("2026-12-04")).toBe("04.12.2026");
  });
});

describe("txt_dates the parts of a date and a day from its numbers", () => {
  it("names the weekday and the month of a day in the language of the app", () => {
    expect(weekdayName("2026-10-05", "short")).toBe("Mon");
    expect(weekdayName("2026-10-08", "long")).toBe("Thursday");
    expect(monthTitle("2026-10-05")).toBe("October 2026");
  });

  it("puts a day on the calendar together from its numbers, as the server writes it", () => {
    expect(calendarDay(2027, 3, 1)).toBe("2027-03-01");
    expect(calendarDay(812, 12, 31)).toBe("0812-12-31");
  });
});
