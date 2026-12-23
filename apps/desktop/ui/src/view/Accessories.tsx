import type { Accessory } from "@sneck/contracts";
import { age, moment } from "./ages";
import { PictureView, tintStyle } from "./Pictures";

/** The small things at the end of a row. */
export function Accessories({ of }: { of: readonly Accessory[] }) {
  if (of.length === 0) return null;
  return (
    <span className="accessories">
      {of.map((one, index) => (
        <span
          key={index}
          className={one.is_tag ? "accessory tag" : "accessory"}
          style={tintStyle(one.tint)}
          title={one.hint ?? (one.date != null ? moment(one.date) : undefined)}
        >
          {one.picture && <PictureView picture={one.picture} />}
          <span className="accessory-words">{textOf(one)}</span>
        </span>
      ))}
    </span>
  );
}

function textOf({ text, date }: Accessory): string {
  return [text, date != null ? age(date, Date.now()) : undefined].filter(Boolean).join(" ");
}

/** The same in words. */
export function accessoryWords(of: readonly Accessory[]): string[] {
  return of.flatMap((one) => {
    const text = [one.text, one.date != null ? moment(one.date) : undefined, one.hint];
    return text.filter((words): words is string => Boolean(words)).slice(0, 2).join(", ") || [];
  });
}
