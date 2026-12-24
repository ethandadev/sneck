import { describe, expect, test } from "vitest";
import { addDays, addMonths, daysIn, readDate, readTime, weekday, writeDay } from "./dates";
import { filterRanked } from "./match";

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
