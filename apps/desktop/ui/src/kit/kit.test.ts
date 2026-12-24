import { describe, expect, test } from "vitest";
import {
  addDays,
  addMonths,
  daysIn,
  isOutside,
  limitWords,
  readDate,
  readTime,
  readTyped,
  todayWithin,
  usualTime,
  weekday,
  writeDay,
  writeToday,
} from "./dates";
import { filterRanked } from "./match";

/** With what keeps a date on one line. */
const whole = (words: string) => words.replaceAll("-", "-\u2060");

describe("dates", () => {
  test("reads only days that exist", () => {
    expect(readDate("2028-02-29")).toEqual({ day: { year: 2028, month: 2, day: 29 } });
    for (const text of ["2026-02-29", "2026-13-01", "2026-00-10", "2026-04-31", "23.12.2026", "", "2026-12"]) {
      expect(readDate(text), text).toBeUndefined();
    }
    expect(readDate("2026-12-23T9:05")).toMatchObject({ time: "09:05" });
    expect(readDate("2026-12-23T24:00")).toBeUndefined();
  });

  test("reads times as people type them", () => {
    expect(["9:05", "0905", "14.30", "905"].map(readTime)).toEqual(["09:05", "09:05", "14:30", "09:05"]);
    expect(["24:00", "12:60", "9", "noon"].map(readTime)).toEqual(Array(4).fill(undefined));
  });

  test("counts like the calendar, day by day through 12 years", () => {
    let day = { year: 2019, month: 12, day: 30 };
    const clock = new Date(Date.UTC(2019, 11, 30));
    for (let count = 0; count < 4400; count += 1) {
      expect(writeDay(day)).toBe(clock.toISOString().slice(0, 10));
      expect(weekday(day)).toBe((clock.getUTCDay() + 6) % 7);
      day = addDays(day, 1);
      clock.setUTCDate(clock.getUTCDate() + 1);
    }
  });

  test("another month keeps the day where it can", () => {
    expect(writeDay(addMonths({ year: 2026, month: 1, day: 31 }, 1))).toBe("2026-02-28");
    expect(writeDay(addMonths({ year: 2026, month: 1, day: 15 }, -1))).toBe("2025-12-15");
    expect(daysIn(2100, 2)).toBe(28);
  });
});

describe("the limits of a date", () => {
  const limits = { earliest: "2026-12-23T14:00", latest: "2027-01-10" };

  test("a day counts if a part of it does, and a time has to fit as well", () => {
    expect(["2026-12-22", "2026-12-23", "2027-01-10", "2027-01-11"].map((day) => isOutside(day, limits))).toEqual([
      true,
      false,
      false,
      true,
    ]);
    expect(readTyped("2026-12-23", "13:59", true, limits)).toEqual({
      problem: whole("Pick a date from 2026-12-23 14:00 to 2027-01-10"),
    });
    expect(readTyped("2026-12-23", "14:00", true, limits)).toEqual({ value: "2026-12-23T14:00" });
    expect(readTyped("2027-01-10", "23:59", true, limits)).toEqual({ value: "2027-01-10T23:59" });
    expect(readTyped("2026-12-23", "", false, limits)).toEqual({ value: "2026-12-23" });
  });

  test("nothing typed is no date, and half of it is a mistake", () => {
    expect(readTyped(" ", "", true, limits)).toEqual({ value: "" });
    expect(readTyped("", "14:00", true, {})).toEqual({ problem: "Type a date such as 2026-12-23" });
    expect(readTyped("2026-12-24", "", true, {})).toEqual({ problem: "Type a time such as 14:00" });
  });

  test("says only the limits that are there", () => {
    expect(limitWords({}, true)).toBeUndefined();
    expect(limitWords({ earliest: "2026-12-23T14:00" }, false)).toBe(
      whole("Pick a date from 2026-12-23 on"),
    );
    expect(limitWords({ latest: "2027-01-10" }, true)).toBe(
      whole("Pick a date up to 2027-01-10"),
    );
  });

  test("the calendar opens at a day that counts, with a time that counts", () => {
    expect(writeDay(todayWithin({}))).toBe(writeToday());
    expect(writeDay(todayWithin({ latest: "2001-02-03" }))).toBe("2001-02-03");
    expect(writeDay(todayWithin({ earliest: "2999-02-03T10:00" }))).toBe("2999-02-03");
    const day = { year: 2026, month: 12, day: 23 };
    expect(usualTime(day, {})).toBe("09:00");
    expect(usualTime(day, limits)).toBe("14:00");
    expect(usualTime(day, { latest: "2026-12-23T08:30" })).toBe("08:30");
  });
});

describe("the filter of a list", () => {
  const find = (text: string, items: string[]) => filterRanked(items, text, (item) => [item]);

  test("puts whole words before beginnings, and those before the rest", () => {
    expect(find("hall", ["Marshall", "Hallway", "Front hall", "Hall"])).toEqual([
      "Hall",
      "Hallway",
      "Front hall",
      "Marshall",
    ]);
  });

  test("does not care about accents and capitals", () => {
    expect(find("resume", ["Résumé", "Other"])).toEqual(["Résumé"]);
  });

  test("every word has to fit, and an empty text keeps all", () => {
    expect(find("front door", ["Front hall", "Front door"])).toEqual(["Front door"]);
    expect(find("  ", ["b", "a"])).toEqual(["b", "a"]);
  });
});
