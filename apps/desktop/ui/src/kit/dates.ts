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

function today(): Day {
  const now = new Date();
  return { year: now.getFullYear(), month: now.getMonth() + 1, day: now.getDate() };
}

export function writeToday(): string {
  return writeDay(today());
}

/** The first and the last date that count, written like a date itself. Each of
 * them can have a time, also where the date has none. */
export interface Limits {
  earliest?: string | null | undefined;
  latest?: string | null | undefined;
}

/** Whether a date lies before the first or after the last one. A date without a
 * time stands for its whole day. */
export function isOutside(date: string, { earliest, latest }: Limits): boolean {
  const both = (limit: string) => Math.min(date.length, limit.length);
  const isBefore = (limit: string) => date.slice(0, both(limit)) < limit.slice(0, both(limit));
  const isAfter = (limit: string) => date.slice(0, both(limit)) > limit.slice(0, both(limit));
  return (earliest != null && isBefore(earliest)) || (latest != null && isAfter(latest));
}

/** The limits as a sentence, or nothing if there are none. */
export function limitWords({ earliest, latest }: Limits, withTime: boolean): string | undefined {
  // The joiner after a hyphen keeps a date on one line.
  const words = (limit: string) =>
    limit
      .slice(0, withTime ? undefined : 10)
      .replace("T", " ")
      .replaceAll("-", "-\u2060");
  if (earliest && latest) return `Pick a date from ${words(earliest)} to ${words(latest)}`;
  if (earliest) return `Pick a date from ${words(earliest)} on`;
  return latest ? `Pick a date up to ${words(latest)}` : undefined;
}

/** The value of what is typed, or what is wrong with it. */
export function readTyped(
  dayText: string,
  timeText: string,
  withTime: boolean,
  limits: Limits,
): { value?: string; problem?: string | undefined } {
  if (dayText.trim() === "" && timeText.trim() === "") return { value: "" };
  const day = readDate(dayText)?.day;
  if (!day) return { problem: "Type a date such as 2026-12-23" };
  const date = writeDay(day);
  if (isOutside(date, limits)) return { problem: limitWords(limits, withTime) };
  if (!withTime) return { value: date };
  const time = readTime(timeText);
  if (!time) return { problem: "Type a time such as 14:00" };
  const value = `${date}T${time}`;
  return isOutside(value, limits) ? { problem: limitWords(limits, withTime) } : { value };
}

/** Where the calendar opens as long as no date is chosen. */
export function todayWithin({ earliest, latest }: Limits): Day {
  const now = writeToday();
  const nearest = [earliest, latest].find(
    (limit, index) => limit != null && isOutside(now, index === 0 ? { earliest } : { latest }),
  );
  return readDate(nearest?.slice(0, 10) ?? now)?.day ?? today();
}

/** The time that a day picked from the calendar starts with. */
export function usualTime(day: Day, limits: Limits): string {
  const date = writeDay(day);
  if (!isOutside(`${date}T09:00`, limits)) return "09:00";
  const limit = [limits.earliest, limits.latest].find((one) => one?.startsWith(`${date}T`));
  return limit?.slice(11, 16) ?? "09:00";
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
