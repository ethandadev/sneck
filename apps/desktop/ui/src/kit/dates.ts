/** A day without a time zone. Months count from 1. */
export interface Day {
  year: number;
  month: number;
  day: number;
}

const pattern = /^(\d{4})-(\d{1,2})-(\d{1,2})(?:[T ](\d{1,2}):(\d{2}))?$/;

/** Reads `2026-12-23` with or without `T14:00`. Nothing for a day that does not
 * exist, such as February 30. */
export function readDate(text: string): { day: Day; time?: string } | undefined {
  const match = pattern.exec(text.trim());
  if (!match) return undefined;
  const [year, month, day, hours, minutes] = match.slice(1).map(Number) as number[];
  const value = { year: year ?? 0, month: month ?? 0, day: day ?? 0 };
  if (value.month < 1 || value.month > 12) return undefined;
  if (value.day < 1 || value.day > daysIn(value.year, value.month)) return undefined;
  if (match[4] === undefined) return { day: value };
  if ((hours ?? 0) > 23 || (minutes ?? 0) > 59) return undefined;
  return { day: value, time: `${two(hours ?? 0)}:${two(minutes ?? 0)}` };
}

/** Reads `9:05` or `0905` as `09:05`. */
export function readTime(text: string): string | undefined {
  const match = /^(\d{1,2})[:.]?(\d{2})$/.exec(text.trim());
  if (!match || Number(match[1]) > 23 || Number(match[2]) > 59) return undefined;
  return `${two(Number(match[1]))}:${match[2]}`;
}

export function writeDay({ year, month, day }: Day): string {
  return `${String(year).padStart(4, "0")}-${two(month)}-${two(day)}`;
}

function two(value: number): string {
  return String(value).padStart(2, "0");
}

export function daysIn(year: number, month: number): number {
  return asDate({ year, month: month + 1, day: 0 }).getUTCDate();
}

export function addDays(day: Day, count: number): Day {
  return fromDate(asDate({ ...day, day: day.day + count }));
}

/** The same day of another month, or its last one if it is shorter. */
export function addMonths({ year, month, day }: Day, count: number): Day {
  const first = fromDate(asDate({ year, month: month + count, day: 1 }));
  return { ...first, day: Math.min(day, daysIn(first.year, first.month)) };
}

/** 0 is Monday. */
export function weekday(day: Day): number {
  return (asDate(day).getUTCDay() + 6) % 7;
}

export function today(): Day {
  const now = new Date();
  return { year: now.getFullYear(), month: now.getMonth() + 1, day: now.getDate() };
}

/** Such as "Wednesday, December 23, 2026". */
export function dayWords(day: Day): string {
  return asDate(day).toLocaleDateString("en-US", {
    timeZone: "UTC",
    weekday: "long",
    year: "numeric",
    month: "long",
    day: "numeric",
  });
}

export function monthWords(day: Day): string {
  return asDate(day).toLocaleDateString("en-US", { timeZone: "UTC", year: "numeric", month: "long" });
}

// UTC has no days of 23 or 25 hours.
function asDate({ year, month, day }: Day): Date {
  const date = new Date(0);
  date.setUTCFullYear(year, month - 1, day);
  return date;
}

function fromDate(date: Date): Day {
  return { year: date.getUTCFullYear(), month: date.getUTCMonth() + 1, day: date.getUTCDate() };
}
