const steps = [
  ["y", 365 * 24 * 60 * 60],
  ["mo", 30 * 24 * 60 * 60],
  ["w", 7 * 24 * 60 * 60],
  ["d", 24 * 60 * 60],
  ["h", 60 * 60],
  ["min", 60],
] as const;

/** A short age such as "3 d", and "in 2 h" for a time that is still to come. */
export function age(at: number, now: number): string {
  const seconds = Math.round(Math.abs(now - at) / 1000);
  for (const [unit, length] of steps) {
    if (seconds < length) continue;
    const words = `${Math.floor(seconds / length)} ${unit}`;
    return at > now ? `in ${words}` : words;
  }
  return "now";
}

/** The whole date, for the pointer and for reading aloud. */
export function moment(at: number): string {
  return new Date(at).toLocaleString("en-US", { dateStyle: "long", timeStyle: "short" });
}
