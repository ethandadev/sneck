import type { Effect, Picture, ResolvedCall, Target } from "@sneck/contracts";
import { icon } from "./rows";
import { type Draft, draft, type OpenSample, type SampleView } from "./views";

const extension = { kind: "extension", extension: "sample-tickets", command: "list" } as const;
const action = (name: string) => ({ kind: "action", action: name }) as const;
const web = (name: string): Picture => ({
  source: { from: "web", url: `https://pictures.example/${name}.png` },
  shape: "rounded",
});

const here = (does: string): Effect => ({ reach: "here", does, leaves: [] });
const computer = (does: string): Effect => ({ reach: "computer", does, leaves: [] });
const outside = (does: string, leaves: string[]): Effect => ({ reach: "outside", does, leaves });

/** The actions of a ticket, with a section, keys and a menu. */
function ticketPanel(extra: Draft[] = []): Draft {
  return draft("action-panel", {}, [
    draft("panel-action", { title: "Open ticket", on_run: "open", picture: icon("eye") }),
    draft("panel-action", {
      title: "Copy the address",
      on_run: "copy",
      picture: icon("copy"),
      keys: { held: ["command", "shift"], key: "c" },
    }),
    draft("panel-section", { title: "Change" }, [
      draft(
        "panel-menu",
        { title: "Set the state", picture: icon("circle-dot"), filters: true, on_open: "states" },
        ["Open", "Waiting", "Done"].map((title) =>
          draft("panel-action", { title, on_run: `state-${title}` }),
        ),
      ),
      draft("panel-action", {
        title: "Delete ticket",
        on_run: "delete",
        style: "danger",
        picture: icon("trash-2"),
        keys: { held: ["control"], key: "x" },
      }),
    ]),
    ...extra,
  ]);
}

const states = ["Open", "Waiting", "Done"];
function ticket(index: number, more: Partial<{ detail: Draft }> = {}): Draft {
  const state = states[index % 3] ?? "Open";
  const hue = (["blue", "orange", "green"] as const)[index % 3] ?? "blue";
  const isWaiting = state === "Waiting";
  return draft(
    "list-item",
    {
      key: `ticket-${index}`,
      title: `Sample ticket ${index + 1}`,
      subtitle: ["The door does not close", "A light is broken", "New chairs"][index % 3] ?? null,
      picture: {
        ...icon(["door-open", "lightbulb", "armchair"][index % 3] ?? "square"),
        ...(isWaiting && { tint: { kind: "named", hue: "yellow" } as const }),
      },
      accessories: [
        { text: state, tint: { kind: "named", hue }, is_tag: true },
        {
          date: Date.now() - (index + 1) * 7_000_000,
          is_tag: false,
          ...(isWaiting && { tint: { kind: "named", hue: "red" } as const }),
        },
      ],
      keywords: [state],
    },
    [ticketPanel(), ...(more.detail ? [more.detail] : [])],
  );
}

const onTicket: SampleView["on"] = (view: OpenSample, handler) => {
  if (handler === "copy") {
    view.toast({ kind: "success", title: "Copied", text: "The address of the ticket", buttons: [] });
  }
  if (handler === "delete") {
    view.change({
      change: "alert",
      alert: {
        title: "Delete this ticket?",
        text: "It is gone for everyone who can see it.",
        yes: "Delete it",
        yes_is_danger: true,
        no: "Keep it",
        can_remember: true,
        on_answer: "answer",
      },
    });
  }
  if (handler === "answer") view.change({ change: "alert", alert: null });
};

const people = ["Ana", "Ben", "Cleo"];

/** The menu of people knows nobody until it opens, and searches by itself. */
const onPeople: SampleView["on"] = (view: OpenSample, handler, value) => {
  if (handler !== "people") return;
  const text = value.kind === "value" ? String(value.value).toLowerCase() : "";
  const found = people.filter((name) => name.toLowerCase().includes(text));
  view.fill(
    "Give it to",
    found.map((title) => draft("panel-action", { title, on_run: `give-${title}` })),
  );
};

const text = `# Door does not close

The **front door** of the sample house stays open by *a finger*. It started on Monday.

1. Lift the door a little
2. Push it to the frame
   - It scrapes at the top
   - The latch does not move
3. Let go

| Part | Price | Days |
| :--- | ---: | ---: |
| Latch | 12.50 | 3 |
| Hinge | 8.00 | 14 |

> The old latch has no number on it.

\`\`\`sh
measure --door front --unit mm
\`\`\`

- [x] Take a photo
- [ ] Order the latch

More about latches: [the sample guide](https://guide.example/latches).
<b>This is no HTML.</b>
`;

const facts = draft("metadata", {}, [
  draft("metadata-text", { label: "State", text: "Open", picture: icon("circle-dot") }),
  draft("metadata-text", { label: "Number", text: "4711" }),
  draft("divider"),
  draft("metadata-link", {
    label: "Address",
    text: "Ticket 4711",
    url: "https://tickets.example/t/4711",
  }),
  draft("metadata-tags", { label: "Labels" }, [
    draft("tag", { text: "House", tint: { kind: "named", hue: "purple" }, on_press: "tag" }),
    draft("tag", { text: "Urgent", tint: { kind: "exact", light: "#ffcc00", dark: "#554400" } }),
  ]),
]);

const pages = {
  list: draft(
    "list",
    {
      search: { hint: "Find a ticket", filter: "ranked", wait_for_pause: false },
      title: "Tickets",
      on_more: "more",
    },
    [
      draft("dropdown", { name: "state", info: "State", default: "all" }, [
        draft("dropdown-item", { value: "all", title: "All tickets" }),
        draft("section", { title: "State" }, [
          ...states.map((state) => draft("dropdown-item", { value: state, title: state })),
        ]),
      ]),
      draft("section", { title: "Today", subtitle: "3 tickets" }, [0, 1, 2].map((i) => ticket(i))),
      draft(
        "section",
        { title: "Earlier" },
        Array.from({ length: 17 }, (_, i) => ticket(i + 3)),
      ),
    ],
  ),
  split: draft(
    "list",
    {
      search: { hint: "Find a ticket", filter: "ranked", wait_for_pause: false },
      title: "Tickets",
      shows_detail: true,
    },
    Array.from({ length: 12 }, (_, i) =>
      ticket(i, {
        detail: draft("detail", { markdown: text.replace("Door", `Ticket ${i + 1}: door`) }, [
          facts,
        ]),
      }),
    ),
  ),
  grid: draft(
    "grid",
    {
      search: { hint: "Find a picture", filter: "ranked", wait_for_pause: false },
      title: "Pictures",
      layout: { columns: 5, shape: [4, 3], fit: "fill", inset: "none" },
    },
    [
      draft(
        "section",
        { title: "Doors", subtitle: "7 pictures" },
        Array.from({ length: 7 }, (_, i) =>
          draft(
            "grid-item",
            {
              key: `door-${i}`,
              picture: web(`door-${i}`),
              picture_words: `A drawn figure on a colored ground, number ${i + 1}`,
              title: `Door ${i + 1}`,
              subtitle: "Sample picture",
            },
            [ticketPanel()],
          ),
        ),
      ),
      draft(
        "section",
        {
          title: "Signs",
          layout: { columns: 8, shape: [1, 1], fit: "contain", inset: "medium" },
        },
        ["🚪", "🔑", "🪑", "💡", "🧰", "🪟", "🛠️", "🧹", "📦", "🧱"].map((sign, i) =>
          draft(
            "grid-item",
            {
              key: `sign-${i}`,
              picture: { source: { from: "text", text: sign }, shape: "plain" },
              picture_words: `Sign ${i + 1}`,
            },
            [ticketPanel()],
          ),
        ),
      ),
    ],
  ),
  detail: draft("detail", { title: "Door does not close", markdown: text }, [facts, ticketPanel()]),
};

/** A form of our own with every kind of field. */
function form(more: { error?: string; leaves?: boolean } = {}): Draft {
  return draft("form", { title: "Report something broken" }, [
    draft("form-text", {
      title: "What is broken?",
      text: "This is a sample. Nothing in it is sent anywhere.",
    }),
    draft("text-field", {
      name: "title",
      label: "Title",
      hint: "In a few words",
      error: more.error ?? null,
    }),
    draft("text-field", {
      name: "text",
      label: "What happens",
      lines: true,
      markdown: true,
      info: "Say what you expected as well.",
    }),
    draft("dropdown", { name: "place", label: "Place" }, [
      draft("dropdown-item", { value: "door", title: "Front door", picture: icon("door-open") }),
      draft("dropdown-item", { value: "hall", title: "Hall", picture: icon("lamp-ceiling") }),
    ]),
    draft("tag-picker", { name: "labels", label: "Labels", default: ["house"] }, [
      draft("dropdown-item", { value: "house", title: "House" }),
      draft("dropdown-item", { value: "urgent", title: "Urgent" }),
    ]),
    draft("date-field", { name: "day", label: "Since", default: "2026-12-21" }),
    draft("file-picker", { name: "photos", label: "Photos", several: true }),
    draft("text-field", { name: "code", label: "Code for the door", secret: true }),
    draft("checkbox", { name: "again", text: "This happened before", label: "History" }),
    draft("action-panel", {}, [
      draft("panel-action", { title: "Send the report", submits: true, on_run: "send" }),
      draft("panel-action", { title: "Copy it as text", submits: true, on_run: "copy" }),
    ]),
  ]);
}

const formEffects = {
  send: outside("Sends the title and the text to reports.example.", ["title", "text"]),
  copy: computer("Copies the report."),
};

/** A form that shows what comes out while the person types. */
const live = draft("form", { title: "Test a pattern", on_change: "typed" }, [
  draft("text-field", { name: "pattern", label: "Pattern", default: "\\d+" }),
  draft("text-field", { name: "text", label: "Text", lines: true, default: "Room 12, door 7" }),
  draft("exact-text", {
    label: "Matches",
    text: "Room 12, door 7",
    marks: [
      { tone: "success", label: "Match", start: 5, end: 7 },
      { tone: "success", label: "Match", start: 14, end: 15 },
    ],
  }),
  draft("notice", { tone: "success", text: "2 matches" }),
  draft(
    "action-panel",
    {},
    [draft("panel-action", { title: "Copy the matches", submits: true, on_run: "copy" })],
  ),
]);

const longTitle =
  "Every single thing that anybody in the whole house has ever reported about doors, windows, lights and chairs since the very first day";
const longWord = "Donaudampfschifffahrtselektrizitätenhauptbetriebswerkbauunterbeamtengesellschaft";
const long = draft("detail", { title: longTitle, markdown: `${longWord}\n\n${text}` }, [
  draft("metadata", {}, [
    draft("metadata-text", { label: `Label ${longWord}`, text: longWord }),
    draft("metadata-link", { label: "Address", text: longWord, url: `https://x.example/${longWord}` }),
  ]),
  draft("action-panel", {}, [
    draft("panel-action", { title: `Open ${longTitle}`, on_run: "open" }),
    draft("panel-action", { title: `Copy ${longWord}`, on_run: "copy" }),
  ]),
]);

const empty = (children: Draft[] = []) =>
  draft(
    "list",
    { title: "Tickets", search: { hint: "Find a ticket", filter: "owner", wait_for_pause: false } },
    children,
  );

const ready = { title: "Tickets", owner: extension, on: onTicket };
const own = (title: string, page: Draft, effects: { [handler: string]: Effect }): SampleView => ({
  title,
  owner: action("sample"),
  pages: [page],
  effects,
});
const network = {
  code: "network",
  host: "tickets.example",
  message: "tickets.example did not answer",
  sent: true,
} as const;

/** Sample views by name. */
export const views: { [name: string]: SampleView } = {
  list: { ...ready, pages: [pages.list] },
  split: { ...ready, pages: [pages.split] },
  grid: { ...ready, title: "Pictures", pages: [pages.grid] },
  detail: { ...ready, pages: [pages.detail] },
  form: own("Report", form(), formEffects),
  "form-error": own("Report", form({ error: "Type a title first" }), formEffects),
  live: own("Test a pattern", live, { copy: computer("Copies the matches."), typed: here("") }),
  exact: own(
    "Clean a link",
    draft("detail", {}, [
      draft("notice", { tone: "success", text: "Two parts that only track you are gone" }),
      draft("exact-text", {
        label: "Before",
        text: "https://shop.example/door?id=7&utm_source=mail&fbclid=x1",
        marks: [
          { tone: "danger", label: "Tracking", start: 31, end: 46 },
          { tone: "danger", label: "Tracking", start: 47, end: 56 },
        ],
      }),
      draft("exact-text", { label: "After", text: "https://shop.example/door?id=7", marks: [] }),
      draft("divider"),
      draft("drawing", { name: "sample-door", words: "A door that stands open" }),
      draft("action-panel", {}, [
        draft("panel-action", { title: "Copy the clean link", on_run: "copy" }),
        draft("panel-action", { title: "Paste it", on_run: "paste" }),
      ]),
    ]),
    { copy: computer("Copies the link."), paste: computer("Pastes the link into Notes.") },
  ),
  loading: { ...ready, pages: [empty()], state: { state: "loading" } },
  "loading-first": { ...ready, pages: [], state: { state: "loading" } },
  "loading-grid": {
    ...ready,
    pages: [
      draft("grid", {
        title: "Pictures",
        layout: { columns: 5, shape: [4, 3], fit: "fill", inset: "none" },
      }),
    ],
    state: { state: "loading" },
  },
  "loading-detail": {
    ...ready,
    pages: [draft("detail", { title: "Door does not close", loading: true })],
    state: { state: "loading" },
  },
  partial: {
    ...ready,
    pages: [pages.list],
    state: { state: "partial", why: "Still looking in older tickets", still_working: true },
  },
  stopped: own(
    "Test a pattern",
    live,
    { copy: computer("Copies the matches."), typed: here("") },
  ),
  failed: { ...ready, pages: [empty()], state: { state: "failed", problem: network } },
  "failed-with-rows": {
    ...ready,
    pages: [pages.list],
    state: { state: "failed", problem: network },
  },
  "failed-form": {
    ...own("Report", form(), formEffects),
    state: { state: "failed", problem: network },
  },
  empty: {
    ...ready,
    pages: [
      empty([
        draft("empty", { title: "No tickets", text: "Report something first.", picture: icon("inbox") }, [
          draft("action-panel", {}, [
            draft("panel-action", { title: "Report something", on_run: "open" }),
          ]),
        ]),
      ]),
    ],
  },
  "empty-plain": { ...ready, pages: [empty()] },
  long: { ...ready, title: longTitle, pages: [long] },
  "long-list": {
    ...ready,
    title: longTitle,
    pages: [
      draft("list", { title: longTitle }, [
        draft("section", { title: longTitle, subtitle: longTitle }, [
          draft(
            "list-item",
            {
              key: "long",
              title: longTitle,
              subtitle: longTitle,
              picture: icon("ticket"),
              accessories: [
                { text: longWord, is_tag: true },
                { text: longWord, is_tag: false },
              ],
            },
            [draft("action-panel", {}, [
              draft("panel-action", { title: `Open ${longTitle}`, on_run: "open" }),
            ])],
          ),
          ticket(1),
        ]),
      ]),
    ],
  },
  many: {
    ...ready,
    pages: [
      draft(
        "list",
        { search: { hint: "Find a ticket", filter: "ranked", wait_for_pause: false } },
        // Three nodes for each item, and a view has 20,000 at most.
        Array.from({ length: 6000 }, (_, i) =>
          draft("list-item", { key: `t${i}`, title: `Sample ticket ${i + 1}` }, [
            draft("action-panel", {}, [
              draft("panel-action", { title: "Open ticket", on_run: "open" }),
            ]),
          ]),
        ),
      ),
    ],
  },
  toast: {
    ...ready,
    pages: [pages.list],
    toast: {
      kind: "failure",
      title: "The ticket was not saved",
      text: "tickets.example did not answer.",
      buttons: [
        { title: "Try again", keys: { held: ["command"], key: "r" }, on_press: "again" },
        { title: "Copy the message", on_press: "copy" },
      ],
    },
  },
  menu: {
    ...ready,
    pages: [
      draft("list", {}, [
        draft("list-item", { key: "ticket", title: "Sample ticket" }, [
          draft("action-panel", {}, [
            draft("panel-action", { title: "Open ticket", on_run: "open" }),
            draft("panel-menu", {
              title: "Give it to",
              keys: { held: ["command", "shift"], key: "g" },
              filters: false,
              loading: true,
              on_open: "people",
              on_search: "people",
            }),
          ]),
        ]),
      ]),
    ],
    on: onPeople,
  },
  "toast-long": {
    ...ready,
    pages: [pages.list],
    toast: {
      kind: "failure",
      title: "The ticket of the northern warehouse was not saved",
      text: "tickets.example did not answer, and it did not answer a second time.",
      buttons: [
        { title: "Try to save the ticket once more in a while", on_press: "again" },
        { title: "Copy the whole message for the people who can help", on_press: "copy" },
      ],
    },
  },
  "toast-working": {
    ...ready,
    pages: [pages.list],
    toast: { kind: "working", title: "Saving the ticket", buttons: [] },
  },
  alert: {
    ...ready,
    pages: [pages.list],
    also: [
      {
        change: "alert",
        alert: {
          title: "Take the ticket over?",
          text: "Ana worked on it an hour ago.",
          yes: "Take it over",
          yes_is_danger: false,
          no: "Leave it to Ana",
          can_remember: true,
          on_answer: "answer",
        },
      },
    ],
  },
  "alert-danger": {
    ...ready,
    pages: [pages.list],
    also: [
      {
        change: "alert",
        alert: {
          title: "Delete 3 tickets?",
          text: "They are gone for everyone who can see them.",
          yes: "Delete 3 tickets",
          yes_is_danger: true,
          no: "Keep them",
          can_remember: false,
          on_answer: "answer",
        },
      },
    ],
  },
};
views.stopped = {
  ...(views.stopped as SampleView),
  state: { state: "partial", why: "Stopped: this pattern takes too long", still_working: false },
};

export function file(index: number): Target {
  return {
    kind: "file",
    id: `/Users/sample/.Trash/Old report ${index}.txt`,
    name: `Old report ${index}.txt`,
    facts: { bytes: 1200 * index },
    shown: [`${index}.2 KB`, "Deleted on December 12"],
  };
}

export function call(more: Partial<ResolvedCall> = {}): ResolvedCall {
  return {
    operation: { extension: null, action: "extract", operation: "list" },
    risk: "read",
    does: "Lists every address found. Changes nothing.",
    confirm: null,
    input: {
      values: { kind: "emails", source: "clipboard" },
      sources: { kind: "assistant", source: "assistant" },
    },
    tool_input: null,
    reads: [{ from: "clipboard", what: "The text you copied at 14:01, 640 characters" }],
    targets: [],
    sends: [],
    notes: [],
    ...more,
  };
}
