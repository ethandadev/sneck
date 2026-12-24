import type { ListItem } from "@sneck/contracts";
import { computer, extension, here, outside, own } from "./parts";
import { door, exact, picture, swatch } from "./pictures";
import { icon } from "./rows";
import { type Draft, draft, type OpenSample, type SampleView } from "./views";

const item = (key: string, title: string, more: Partial<ListItem> = {}, children: Draft[] = []) =>
  draft("list-item", { key, title, ...more }, children);
const act = (title: string, on_run: string) => draft("panel-action", { title, on_run });
const ready = (title: string, page: Draft): SampleView => ({
  title,
  owner: extension,
  pages: [page],
});

const red = exact("#c0261e80", "#ff9d94a0");
const pictures = draft("list", { search: { filter: "ranked", wait_for_pause: false } }, [
  draft("section", { title: "Pictures inside the message" }, [
    item("png", "A door as PNG", { picture: picture(door("png"), { shape: "rounded" }) }),
    item("jpeg", "A door as JPEG", { picture: picture(door("jpeg"), { shape: "circle" }) }),
    item("webp", "A door as WebP", { picture: picture(door("webp")) }),
    item("gif", "A door as GIF", { picture: picture(door("gif")) }),
    item("svg", "A door as SVG", {
      picture: picture(door("svg"), { dark_source: door("night") }),
    }),
    item("broken", "A picture that is damaged", {
      picture: picture(
        { from: "data", media_type: "image/png", base64: "c2FtcGxl" },
        { fallback: { from: "icon", name: "image-off" } },
      ),
    }),
  ]),
  draft("section", { title: "Colors that let the ground through" }, [
    item("swatch", "Red, half of it", {
      picture: swatch(red),
      accessories: [{ text: "#C0261E80", tint: red, is_tag: true }],
    }),
    item("tint", "A sign in the same red", {
      picture: { ...icon("bell"), tint: red },
      accessories: [{ text: "Bell", tint: red, is_tag: false }],
    }),
  ]),
]);

const textPictures = draft("detail", {
  markdown: `# A picture in a text

A door ![door](sneck-picture:/0) as large as a word, and a bell ![bell](sneck-picture:/1) in its color.

![A door that is 240 points wide](sneck-picture:/2)

![A door that is wider than the page](sneck-picture:/3)

Number 7 is missing: ![a door that never came](sneck-picture:/7).
A link to a picture is only text: [the door](sneck-picture:/0).
`,
  pictures: [
    { ...picture(door("svg")), height: 16 },
    { ...icon("bell"), tint: exact("#c0261e", "#ff9d94"), width: 16 },
    { ...picture(door("svg"), { shape: "rounded" }), width: 240 },
    { ...picture(door("svg"), { dark_source: door("night") }), width: 4000, height: 1000 },
  ],
});

const plainGrid = draft(
  "grid",
  { layout: { columns: 4, shape: [4, 3], fit: "contain", inset: "small" } },
  (["png", "jpeg", "webp", "gif", "svg"] as const).map((name, index) =>
    draft("grid-item", {
      key: name,
      picture: picture(door(name)),
      picture_words: index === 1 ? "A door that is drawn with few colors" : null,
    }),
  ),
);

const hints = draft("list", {}, [
  item("all", "Sample ticket 1", {
    subtitle: "The door does not close",
    picture: icon("door-open"),
    hint: "Reported on Monday",
    title_hint: "The whole title is Sample ticket 1",
    subtitle_hint: "It scrapes at the top",
    picture_hint: "An open door",
    accessories: [{ text: "Open", is_tag: true, hint: "Since Monday" }],
  }),
  item("row", "Sample ticket 2", { subtitle: "A light is broken", hint: "Reported on Tuesday" }),
]);

const report = (title: string, link: { text: string; url: string }) =>
  draft("form", { title, link }, [
    draft("text-field", {
      name: "title",
      label: "Title",
      default: "Door does not close",
      on_focus: "in-title",
    }),
    draft("text-field", { name: "text", label: "What happens", lines: true }),
    draft("date-field", { name: "day", label: "Since", with_time: true }),
    draft("dropdown", { name: "place", label: "Place", default: "hall", on_focus: "in-place" }, [
      draft("dropdown-item", { value: "door", title: "Front door" }),
      draft("dropdown-item", { value: "hall", title: "Hall" }),
    ]),
    draft("notice", { tone: "plain", text: "Nothing is chosen yet" }),
    draft("action-panel", {}, [
      draft("panel-action", { title: "Send the report", submits: true, on_run: "send" }),
      draft("panel-action", {
        title: "Start over",
        on_run: "reset",
        keys: { held: ["command", "shift"], key: "x" },
      }),
    ]),
  ]);

const onReport: SampleView["on"] = (view: OpenSample, handler) => {
  if (handler === "reset") {
    for (const { id } of view.all((node) => "name" in node && node.kind !== "drawing")) {
      view.change({ change: "reset", id });
    }
  }
  const notice = view.find((node) => node.kind === "notice");
  const field = { "in-title": "Title", "in-place": "Place" }[handler];
  if (notice?.kind === "notice" && field) {
    view.change({ change: "put", node: { ...notice, text: `You are in the field ${field}` } });
  }
};

const dates = draft("list", {}, [
  item("ticket", "Sample ticket 1", { subtitle: "The door does not close" }, [
    draft("action-panel", {}, [
      draft("panel-action", { title: "Set the last day", on_run: "day", picks_date: { with_time: false } }),
      draft("panel-action", {
        title: "Remind me",
        on_run: "remind",
        keys: { held: ["command"], key: "d" },
        picks_date: { with_time: true, earliest: "2026-12-24T12:00", latest: "2027-01-31" },
      }),
    ]),
  ]),
]);

const onDate: SampleView["on"] = (view: OpenSample, handler, value) => {
  if (value.kind !== "value" || (handler !== "day" && handler !== "remind")) return;
  const date = String(value.value).replace("T", " ");
  view.toast({ kind: "success", title: date ? `The date is ${date}` : "The date is gone", buttons: [] });
};

const menus = draft("list", {}, [
  item("ticket", "Sample ticket 1", { subtitle: "The door does not close" }, [
    draft("action-panel", {}, [
      act("Open ticket", "open"),
      draft("panel-menu", { title: "Move it", picture: icon("folder-input"), selected: true }, [
        act("Nowhere", "nowhere"),
        draft("panel-menu", { title: "Into the house", selected: true, on_open: "house" }, [
          act("Front door", "front-door"),
          draft(
            "panel-menu",
            { title: "First floor", keys: { held: ["command", "shift"], key: "f" } },
            [act("Hall", "hall"), draft("panel-action", { title: "Kitchen", on_run: "kitchen", selected: true })],
          ),
        ]),
        act("Into the garden", "garden"),
      ]),
    ]),
  ]),
]);

const nothing = (props: Parameters<typeof draft<"empty">>[1]) =>
  draft("list", { search: { hint: "Find a ticket", filter: "owner", wait_for_pause: false } }, [
    draft("empty", props, [draft("action-panel", {}, [act("Report something", "open")])]),
  ]);

/** Samples of what only some extensions use. */
export const extras: { [name: string]: SampleView } = {
  pictures: ready("Pictures", pictures),
  "text-pictures": ready("Pictures", textPictures),
  "grid-plain": ready("Pictures", plainGrid),
  hints: ready("Tickets", hints),
  "form-link": {
    ...ready(
      "Report",
      report("Report something broken", { text: "How to report", url: "https://guide.example/report" }),
    ),
    on: onReport,
  },
  "form-link-long": {
    ...own(
      "Report",
      report("Report something that is broken in the northern warehouse", {
        text: "Everything that a good report says",
        url: "https://guide.example/reports/of-things-that-are-broken/in-the-northern-warehouse",
      }),
      {
        send: outside("Sends the report to reports.example.", ["title", "text"]),
        reset: here("Puts every field back to its start."),
      },
    ),
    on: onReport,
  },
  // The letters after the hidden one are turned around when they are drawn.
  "form-link-hidden": {
    ...ready(
      "Report",
      report("Report something broken", { text: "Open the list", url: "sample-notes://lists/a\u202egnp.app" }),
    ),
    on: onReport,
  },
  dates: { ...ready("Tickets", dates), on: onDate },
  "dates-own": {
    ...own("Tickets", dates, {
      day: computer("Writes the date into the sample file."),
      remind: outside("Sends the date to reminders.example.", []),
    }),
    on: onDate,
  },
  menus: ready("Tickets", menus),
  "empty-bare": ready("Tickets", nothing({ picture: icon("inbox") })),
  "empty-text": ready("Tickets", nothing({ text: "Report something first, and it is listed here." })),
};
