/** A time of day as every part of Sneck writes it, such as "14:01". */
export function clockTime(at: number): string {
  const time = new Date(at);
  return [time.getHours(), time.getMinutes()].map((part) => String(part).padStart(2, "0")).join(":");
}

/** The whole date, for the pointer and for reading aloud. */
export function moment(at: number): string {
  const day = new Date(at).toLocaleDateString("en-US", { dateStyle: "long" });
  return `${day} at ${clockTime(at)}`;
}
