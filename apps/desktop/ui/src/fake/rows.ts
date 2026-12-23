import type { ItemKey, Picture, Reach, Row } from "@sneck/contracts";
import { fold } from "../kit/match";

export function icon(name: string): Picture {
  return { source: { from: "icon", name }, shape: "plain" };
}

export function row(
  key: ItemKey,
  title: string,
  reach: Reach,
  enter: string,
  does: string,
  more: Partial<Row> = {},
): Row {
  return { key, title, reach, enter, does, matches: [], leaves: [], has_more: true, ...more };
}

/** Made up for the samples. None of these apps, files or places is real. */
export const usualRows: Row[] = [
  row(
    "action:convert-time",
    "Convert a time zone",
    "here",
    "Show",
    "Shows a time in other cities. Changes nothing.",
    { picture: icon("clock-3") },
  ),
  row(
    "action:start-timer",
    "Start a timer",
    "computer",
    "Start",
    "Starts a timer for 25 minutes on this computer.",
    { picture: icon("timer") },
  ),
  row(
    "file:timesheet",
    "Timesheet.xlsx",
    "computer",
    "Open",
    "Opens ~/Documents/Timesheet.xlsx.",
    { picture: icon("file-spreadsheet"), subtitle: "Documents" },
  ),
  row(
    "action:weather",
    "Check the weather",
    "outside",
    "Look up",
    "Sends the place you typed to api.open-meteo.com. It sees your internet address.",
    { picture: icon("cloud-sun") },
  ),
  row(
    "link:radar",
    "Weather radar",
    "outside",
    "Open",
    "Opens https://radar.example/map in your browser.",
    { picture: icon("radar"), subtitle: "Quick link" },
  ),
  row(
    "extension:tickets",
    "Search tickets",
    "unseen",
    "Open",
    "This extension connects on its own. Sneck cannot see where.",
    { picture: icon("ticket"), subtitle: "Sample extension" },
  ),
  row("app:notes", "Notes", "computer", "Open", "Opens Notes.", {
    picture: { source: { from: "app-icon", app: "example.notes" }, shape: "plain" },
    subtitle: "App",
  }),
  row(
    "action:empty-trash",
    "Empty the Trash",
    "computer",
    "Empty",
    "Deletes everything in the Trash for good. Asks first.",
    { picture: icon("trash-2") },
  ),
  row("action:do-nothing", "Do nothing", "none", "Do it", "Does nothing at all.", {
    picture: icon("circle"),
  }),
  row("action:flip-a-coin", "Flip a coin", "here", "Flip", "Shows heads or tails.", {
    picture: icon("coins"),
  }),
  row("action:clean-a-link", "Clean a link", "here", "Clean", "Takes tracking out of a link.", {
    picture: icon("link-2"),
  }),
  row(
    "action:extract",
    "Extract links and emails",
    "here",
    "List",
    "Lists every address in the copied text.",
    { picture: icon("at-sign") },
  ),
  row("app:mail", "Mail", "computer", "Open", "Opens Mail.", {
    picture: { source: { from: "app-icon", app: "example.mail" }, shape: "plain" },
    subtitle: "App",
  }),
];

const place = /^weather\s+(\S.*)$/i;

/** The rows that fit, with the letters that matched and the words that leave. */
export function search(text: string, rows: readonly Row[] = usualRows): Row[] {
  const typed = place.exec(text)?.[1];
  if (typed) {
    const start = text.length - typed.length;
    const does = `Sends ${typed} to api.open-meteo.com. It sees your internet address.`;
    return rows
      .filter((one) => /weather/i.test(one.title))
      .map((one) =>
        one.key === "action:weather" ? { ...one, does, leaves: [{ start, end: text.length }] } : one,
      );
  }
  const wanted = fold(text.trim());
  if (wanted === "") return [...rows];
  return rows.flatMap((one) => {
    const at = fold(one.title).indexOf(wanted);
    if (at === -1) return [];
    return [{ ...one, matches: [{ start: at, end: at + wanted.length }] }];
  });
}

export const longRow = row(
  "file:long",
  "Quarterly report of the northern warehouse and all of its smaller branches, third version, with the corrections of the second review.docx",
  "computer",
  "Open with the usual app",
  "Opens ~/Documents/Reports/Northern warehouse/Third version/Quarterly report of the northern warehouse and all of its smaller branches, third version, with the corrections of the second review.docx.",
  {
    picture: icon("file-text"),
    subtitle: "Documents, Reports, Northern warehouse, Third version, Corrections",
  },
);

/** A list that no person would read, to see that it stays fast. */
export function manyRows(count: number): Row[] {
  return Array.from({ length: count }, (_, index) =>
    row(
      `file:${index}`,
      `Sample file ${String(index + 1).padStart(6, "0")}.txt`,
      "computer",
      "Open",
      `Opens ~/Samples/Sample file ${index + 1}.txt.`,
      { subtitle: "Samples", picture: icon("file") },
    ),
  );
}
