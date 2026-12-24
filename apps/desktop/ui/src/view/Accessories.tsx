import type { Accessory } from "@sneck/contracts";
import { moment } from "../core/clock";
import { age } from "./ages";
import { PictureView, tinted } from "./Pictures";

/** What a column of small things needs room for in every row. */
export interface Column {
  /** Its longest texts, because letters are not equally wide. */
  texts: string[];
  hasTag: boolean;
  hasPicture: boolean;
}

/** The small things at the end of a row. */
export function Accessories({
  of,
  columns = [],
}: {
  of: readonly Accessory[];
  /** Counted from the end of the row. */
  columns?: readonly Column[];
}) {
  if (of.length === 0) return null;
  return (
    <span className="accessories">
      {of.map((one, index) => {
        const column = columns[of.length - 1 - index];
        return (
          <span
            key={index}
            className="accessory-place"
            data-longest={column?.texts.join("\n")}
            data-tags={column?.hasTag || undefined}
            data-pictures={column?.hasPicture || undefined}
          >
            <span
              className={one.is_tag ? "accessory tag" : "accessory"}
              {...tinted(one.tint)}
              title={one.hint ?? (one.date != null ? moment(one.date) : undefined)}
            >
              {one.picture && <PictureView picture={one.picture} />}
              <span className="accessory-words">{textOf(one)}</span>
            </span>
          </span>
        );
      })}
    </span>
  );
}

// A longer text is a sentence, and the titles need the room more.
const LONGEST = 16;
const MOST_TEXTS = 12;

/** The columns of all rows together, so that they stand below each other. */
export function columnsOf(rows: readonly (readonly Accessory[])[]): Column[] {
  const columns: (Column & { length: number })[] = [];
  for (const row of rows) {
    row.forEach((one, index) => {
      const place = row.length - 1 - index;
      columns[place] ??= { texts: [], hasTag: false, hasPicture: false, length: 0 };
      const column = columns[place];
      column.hasTag ||= one.is_tag;
      column.hasPicture ||= one.picture != null;
      const text = textOf(one);
      if (text.length > LONGEST || text.length < column.length - 1) return;
      if (text.length > column.length) {
        column.length = text.length;
        column.texts = column.texts.filter((known) => known.length >= text.length - 1);
      }
      if (column.texts.length < MOST_TEXTS && !column.texts.includes(text)) {
        column.texts.push(text);
      }
    });
  }
  return columns;
}

function textOf({ text, date }: Accessory): string {
  return [text, date != null ? age(date, Date.now()) : undefined].filter(Boolean).join(" ");
}

/** The same in words. */
export function accessoryWords(of: readonly Accessory[]): string[] {
  return of.flatMap((one) => {
    const text = [one.text, one.date != null ? moment(one.date) : undefined, one.hint];
    return text.filter(Boolean).join(", ") || [];
  });
}
