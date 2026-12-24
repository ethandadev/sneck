import type {
  ApprovalCard,
  Look,
  Prepared,
  Problem,
  Row,
  SearchResults,
  Settings,
  Started,
  System,
  ViewId,
} from "@sneck/contracts";
import { cardGuard, FakeCore, Guard, Refusal } from "./core";
import { longRow, manyRows, search, usualRows } from "./rows";
import { call, file, views } from "./samples";
import { OpenSample, type SampleView } from "./views";

/** What the address of the page asks for. */
export interface Wish {
  scene: string;
  system: System;
}

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));
const unreadable: Problem = {
  code: "failed",
  message: "The search is not running",
  may_have_happened: false,
};

function look(): Look {
  const asks = (query: string) => matchMedia(query).matches;
  return {
    theme: asks("(prefers-color-scheme: dark)") ? "dark" : "light",
    scheduled: false,
    reduced_motion: asks("(prefers-reduced-motion: reduce)"),
    more_contrast: asks("(prefers-contrast: more)"),
  };
}

/** Says what every window hears first. */
function greet(core: FakeCore, system: System, message: string | null = null): void {
  core.whenReady(() =>
    core.notify("window.shown", {
      system,
      system_version: system === "macos" ? [26, 5] : [10, 0],
      look: look(),
      message,
      search: null,
    }),
  );
}

function results(generation: number, rows: Row[], more: Partial<SearchResults> = {}): SearchResults {
  return { generation, revision: 1, rows, waiting_for: [], failed: [], ...more };
}

// The main window.

type Search = (core: FakeCore, text: string, generation: number) => Promise<SearchResults>;

const searches: { [scene: string]: Search } = {
  usual: async (_, text, generation) => results(generation, search(text)),
  nothing: async (_, text, generation) => results(generation, text === "" ? usualRows : []),
  partial: async (core, text, generation) => {
    const rows = search(text);
    void wait(600).then(() =>
      core.notify(
        "search.results",
        results(generation, [longRow, ...rows], { revision: 2, waiting_for: ["old mails"] }),
      ),
    );
    return results(generation, rows, { waiting_for: ["files", "old mails"] });
  },
  waiting: async (_, _text, generation) => results(generation, [], { waiting_for: ["files"] }),
  failed: async (_, text, generation) =>
    results(generation, search(text), {
      failed: [{ name: "files", problem: { code: "timed-out", may_have_happened: false } }],
    }),
  broken: async () => {
    throw new Refusal(unreadable);
  },
  slow: async (_, text, generation) => {
    await wait(700);
    return results(generation, search(text));
  },
  never: () => new Promise(() => {}),
  long: async (_, text, generation) =>
    results(generation, search(text, [longRow, ...usualRows, { ...longRow, key: "file:long-2" }])),
  many: async (_, text, generation) => results(generation, search(text, allRows())),
};

let many: Row[] | undefined;
const allRows = () => (many ??= manyRows(100_000));

const trash = Array.from({ length: 214 }, (_, index) => file(index + 1));
const prepared: { [key: string]: Prepared } = {
  "action:empty-trash": {
    id: "p-trash",
    reach: "computer",
    hold_ms: 1200,
    call: call({
      risk: "destroy",
      does: "Deletes 214 items for good, 3.2 GB",
      confirm: null,
      input: { values: {}, sources: {} },
      reads: [],
      targets: trash,
      notes: ["Size not available for 2 items"],
    }),
  },
  "file:long": {
    id: "p-hidden",
    reach: "computer",
    hold_ms: null,
    call: call({
      risk: "read",
      does: "Opens a hidden file",
      confirm: "Hidden item. Use it?",
      input: { values: {}, sources: {} },
      reads: [],
      targets: [{ kind: "file", id: "/Users/sample/.plan", name: ".plan", facts: {}, shown: [] }],
    }),
  },
};

const started: { [key: string]: (core: FakeCore, open: (name: string) => ViewId) => Started } = {
  "action:convert-time": (_, open) => ({ kind: "opened", view: open("form") }),
  "action:clean-a-link": (_, open) => ({ kind: "opened", view: open("exact") }),
  "extension:tickets": (_, open) => ({ kind: "opened", view: open("list") }),
  "action:start-timer": () => ({
    kind: "done",
    message: "The timer runs until 14:25",
    undo: { id: "u1", what: "Started a timer", until: Date.now() + 8000 },
  }),
  "file:timesheet": () => {
    throw new Refusal({ code: "changed", changes: [] });
  },
  "app:notes": () => {
    throw new Refusal({ code: "permission-missing", permission: "automation-finder", app: null });
  },
  "link:radar": () => {
    throw new Refusal({
      code: "network",
      host: "radar.example",
      message: "radar.example did not answer",
      sent: false,
    });
  },
};

function mainWindow({ scene, system }: Wish): FakeCore {
  const core = new FakeCore("main-window");
  const [kind = "search", name = "usual"] = scene.split("/");
  const guards = new Map<string, Guard>();
  const open = new Map<ViewId, OpenSample>();
  let count = 0;
  const openView = (sample: SampleView): ViewId => {
    const view = new OpenSample(core, `v${(count += 1)}`, sample);
    open.set(view.id, view);
    view.open();
    return view.id;
  };
  const openByName = (wanted: string): ViewId => {
    const sample = views[wanted];
    if (!sample) throw new Error(`There is no sample view called ${wanted}`);
    return openView(sample);
  };
  if (kind === "unreachable") core.isUnreachable = true;

  const find = searches[kind === "search" ? name : "usual"] ?? searches.usual;
  core.on("search.query", ({ text, generation, inside }) => {
    if (inside != null) {
      const actions = ["Show in its folder", "Copy its path", "Open with another app"];
      const rows = actions.map((title, index) => ({
        ...longRow,
        key: `inside:${index}`,
        title,
        subtitle: null,
        picture: null,
        has_more: false,
        enter: "Do it",
        does: `${title}.`,
      }));
      return results(generation, search(text, rows));
    }
    return (find as Search)(core, text, generation);
  });
  core.on("operation.start-item", async ({ key, generation }) => {
    const waits = prepared[key];
    if (waits) {
      guards.set(waits.id, new Guard(waits.hold_ms ?? undefined, 0));
      return { kind: "needs-confirm", prepared: waits };
    }
    if (key === "action:weather") {
      await wait(150);
      core.notify("operation.sent", {
        operation: { extension: null, action: "weather", operation: "look-up" },
        to: "api.open-meteo.com",
        inputs: ["place"],
        started_by: { kind: "item", key, generation },
      });
      await wait(400);
      return { kind: "done", message: "14 degrees and rain, in this sample", undo: null };
    }
    // The first try stops here, so that there is something to try again.
    if (scene === "search/failed" && key === "extension:tickets" && count === 0) {
      return { kind: "opened", view: openByName("failed") };
    }
    return started[key]?.(core, openByName) ?? { kind: "done", message: null, undo: null };
  });
  const forget = ({ id }: { id: string }) => guards.delete(id);
  core.hear("operation.shown", ({ id }) => guards.get(id)?.shown());
  core.hear("operation.hold", ({ id, held }) => guards.get(id)?.held(held));
  core.hear("operation.drop", forget);
  core.on("operation.confirm", ({ id }) => {
    const guard = guards.get(id);
    if (!guard) throw new Refusal({ code: "not-approved", reason: "missing" });
    guard.check();
    guards.delete(id);
    return { kind: "done", message: "Done, in this sample", undo: null };
  });
  core.on("operation.undo", () => ({ kind: "done", message: "The timer is gone again" }));
  core.on("view.used", ({ event }) => {
    const view = open.get(event.view);
    if (!view) throw new Refusal({ code: "not-approved", reason: "missing" });
    return view.used(event);
  });
  core.hear("view.leave", ({ kept }) => {
    open.delete(kept.view);
    core.notify("view.closed", { view: kept.view });
  });

  greet(core, system, kind === "message" ? "Another app already uses Option and Space" : null);
  core.whenReady(() => {
    if (kind === "view") openByName(name);
  });
  return core;
}

// The settings window.

function settingsWindow({ scene, system }: Wish): FakeCore {
  const core = new FakeCore("settings-window");
  greet(core, system);
  let values: { [key: string]: unknown } = {
    "clipboard.image-megabytes": 2048,
    // A damaged value counts as no, as in the settings of the launcher.
    "clipboard.keep": scene !== "file-problem",
    "clipboard.skipped-apps": [],
    "hotkey.open": { held: ["option"], key: "space" },
    "look.theme": "system",
    "notes.file": "",
    "search.funny-actions": true,
  } satisfies Settings;
  const problems: { [key: string]: string } =
    scene === "file-problem"
      ? {
          "clipboard.keep": "This is neither true nor false, so nothing is kept",
          "look.theme": "unknown variant `blue`, expected one of `system`, `light`, `dark`\n",
        }
      : {};
  let reads = 0;
  core.isUnreachable = scene === "unreachable";
  core.on("settings.read", () => {
    reads += 1;
    if (scene === "loading") return new Promise(() => {});
    if (scene === "failed" && reads === 1) {
      throw new Refusal({ code: "storage", reason: { why: "disk-full" } });
    }
    return { values, problems };
  });
  core.on("settings.change", async ({ key, value }) => {
    await wait(50);
    if (scene === "not-saved") {
      throw new Refusal({ code: "storage", reason: { why: "disk-full" } });
    }
    values = { ...values, [key]: value };
    delete problems[key];
    if (key === "look.theme") {
      const chosen = value === "light" || value === "dark" ? value : look().theme;
      core.notify("window.look-changed", { look: { ...look(), theme: chosen } });
    }
    return { values, problems };
  });
  return core;
}

// The approval window.

function card(
  reach: ApprovalCard["reach"],
  shown: ApprovalCard["call"],
  more: Partial<ApprovalCard["question"]>,
): ApprovalCard {
  return {
    id: "a1",
    number: "4F2A",
    reach,
    expires_at: Date.now() + 300_000,
    call: shown,
    question: {
      asked: "Who was in the thread I copied? Add them to my note.",
      model: "Claude",
      earlier: [{ title: "Your question went to Claude", left_at: Date.now() - 60_000 }],
      step: 2,
      title: "Extract links and emails",
      result_goes_to: "api.anthropic.com",
      choices: ["run-and-show", "run-and-send", "skip", "stop"],
      ...more,
    },
  };
}

const cards: { [scene: string]: () => ApprovalCard } = {
  usual: () => card("here", call(), {}),
  sends: () =>
    card(
      "outside",
      call({
        operation: { extension: null, action: "convert-currency", operation: "convert" },
        does: "Fetches the rates of today and converts 100 dollars to rupees.",
        input: {
          values: { amount: "100", from: "USD", to: "INR" },
          sources: { amount: "assistant", from: "assistant", to: "assistant" },
        },
        reads: [],
        sends: [{ to: "www.ecb.europa.eu", inputs: [] }],
      }),
      { title: "Convert a currency" },
    ),
  destroys: () =>
    card(
      "computer",
      call({
        risk: "destroy",
        does: "Deletes 214 items for good, 3.2 GB. This cannot be undone.",
        input: { values: {}, sources: {} },
        reads: [],
        targets: trash,
      }),
      { title: "Empty the Trash", step: 1, earlier: [] },
    ),
  hidden: () =>
    card(
      "outside",
      call({
        risk: "change",
        does: "Opens a link in your browser.",
        input: {
          values: {
            link: "https://ex\u200bample.com/a\u202egnp.exe",
            note: `One line\nand the next, ${"with a lot of words that go on ".repeat(12)}\n`,
          },
          sources: { link: "assistant", note: "assistant" },
        },
        tool_input: { due: { day: "friday" }, radius: 0.5 },
        sends: [{ to: "example.com", inputs: ["link"] }],
        notes: ["The link has hidden characters"],
      }),
      { model: "Local model", result_goes_to: null, title: "Open a link" },
    ),
  renames: () =>
    card(
      "computer",
      call({
        operation: { extension: null, action: "rename-files", operation: "rename" },
        risk: "change",
        does: "Gives 3 files a new name in the same folder.",
        input: { values: { pattern: "{name}, checked" }, sources: { pattern: "assistant" } },
        reads: [{ from: "files", what: "The 3 files you selected" }],
        targets: [
          ["Doors.txt", "Doors, checked.txt"],
          ["Northern warehouse.txt", "Northern warehouse, checked.txt"],
          // The last letters are turned around, so it looks like a text.
          ["Lights.txt", "Lights\u202etxt.exe"],
        ].map(([name = "", newName = ""]) => ({
          kind: "file",
          id: `/Users/sample/Documents/${name}`,
          name,
          facts: { size: 1200, new_name: newName },
          shown: ["1.2 KB", `New name: ${newName}`],
        })),
      }),
      { title: "Rename files" },
    ),
  // The model runs on another computer at home, and that is outside as well.
  "sends-home": () =>
    card(
      "computer",
      call({
        operation: { extension: null, action: "rename-files", operation: "take-back" },
        risk: "change",
        does: "Gives 2 files their old names again.",
        input: { values: { list: "r-12" }, sources: { list: "earlier" } },
        reads: [],
        targets: ["Northern warehouse.txt", "Doors.txt"].map((name) => ({
          kind: "file",
          id: `/Users/sample/Documents/${name}`,
          name,
          facts: {},
          shown: ["renamed at 14:01"],
        })),
      }),
      { model: "Model at home", result_goes_to: "192.168.1.20:11434", title: "Take a rename back" },
    ),
};

export function makeCard(scene: string): ApprovalCard {
  return (cards[scene] ?? cards.usual)?.() as ApprovalCard;
}

function approvalWindow({ scene, system }: Wish): FakeCore {
  const core = new FakeCore("approval-window");
  greet(core, system);
  core.isUnreachable = scene === "unreachable";
  const shown = makeCard(scene);
  const guard = cardGuard(shown.call.risk === "destroy");
  core.hear("approval.shown", () => guard.shown());
  core.hear("approval.hold", ({ held }) => guard.held(held));
  core.on("approval.answer", ({ choice }) => {
    const runs = choice === "run-and-show" || choice === "run-and-send";
    guard.check(runs && shown.call.risk === "destroy");
    return {};
  });
  core.whenReady(() => {
    if (scene === "nothing") return;
    core.notify("approval.show", { card: shown });
    if (scene === "over") setTimeout(() => core.notify("approval.close", { id: shown.id }), 50);
  });
  return core;
}

// The strip and the overlay.

interface StripScene {
  message: string;
  undo: boolean;
  /** The buttons of an extension. */
  buttons?: string[];
}

const strips: { [scene: string]: StripScene } = {
  usual: { message: "Renamed 12 files", undo: true },
  message: { message: "The timer is done", undo: false },
  failed: { message: "Renamed 12 files", undo: true },
  unsure: { message: "Renamed 12 files", undo: true },
  long: {
    message:
      "Renamed 12 files in Documents, Reports, Northern warehouse and moved 3 of them to another folder",
    undo: true,
  },
  offer: { message: "Copied the sample picture", undo: false, buttons: ["Show it"] },
  offers: { message: "Saved the sample", undo: false, buttons: ["Show it", "Copy its path"] },
  "offers-long": {
    message: "Saved the sample in Documents, Reports, Northern warehouse",
    undo: false,
    buttons: ["Show the saved sample in its folder", "Copy the whole path of the saved sample"],
  },
};

function stripWindow({ scene, system }: Wish): FakeCore {
  const core = new FakeCore("strip-window");
  greet(core, system);
  const { message, undo, buttons } = strips[scene] ?? (strips.usual as StripScene);
  core.on("operation.undo", async () => {
    await wait(300);
    if (scene === "failed" || scene === "unsure") {
      throw new Refusal({
        code: "failed",
        message: "2 files are open and keep their names",
        may_have_happened: scene === "unsure",
      });
    }
    return { kind: "done", message: "The 12 files have their old names", undo: null };
  });
  core.whenReady(() =>
    core.notify("strip.show", {
      message,
      undo: undo ? { id: "u2", what: message, until: Date.now() + 8000 } : null,
      offer: buttons
        ? {
            view: "e1",
            number: 1,
            buttons: buttons.map((title, index) => ({ title, on_press: `strip-${index}` })),
          }
        : null,
    }),
  );
  return core;
}

function overlayWindow({ scene, system }: Wish): FakeCore {
  const core = new FakeCore("overlay-window");
  greet(core, system);
  const calm = look().reduced_motion;
  core.whenReady(() =>
    core.notify("overlay.draw", {
      overlay: {
        drawing: "sample-door",
        screen: 0,
        length_ms: 4000,
        motion:
          calm || scene === "still"
            ? { kind: "still" }
            : scene === "steps"
              ? { kind: "steps", every_ms: 1000 }
              : { kind: "smooth" },
        crosses: scene === "whole" ? null : { width: 240, height: 160 },
        over_full_screen: "hides",
      },
    }),
  );
  return core;
}

export type WindowName = "launcher" | "settings" | "approval" | "strip" | "overlay";

const windows: Record<WindowName, (wish: Wish) => FakeCore> = {
  launcher: mainWindow,
  settings: settingsWindow,
  approval: approvalWindow,
  strip: stripWindow,
  overlay: overlayWindow,
};

/** Every scene that the page of the samples links to and that the browser tests
 * look at. */
export const scenes: Record<WindowName, string[]> = {
  launcher: [
    ...Object.keys(searches).map((name) => `search/${name}`),
    ...Object.keys(views).map((name) => `view/${name}`),
    "message",
    "unreachable",
  ],
  settings: ["usual", "loading", "failed", "not-saved", "file-problem", "unreachable"],
  approval: [...Object.keys(cards), "over", "nothing", "unreachable"],
  strip: Object.keys(strips),
  overlay: ["usual", "steps", "still", "whole"],
};

export function makeFake(window: WindowName, wish: Wish): FakeCore {
  return windows[window](wish);
}
