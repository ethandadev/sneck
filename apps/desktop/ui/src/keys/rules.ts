import type { System } from "@sneck/contracts";
import { mainModifier, type Press } from "./press";

/** The part of the interface that has the keyboard. Something that lies on top,
 * such as a menu, takes all keys until it closes. */
export type Place =
  | "search"
  | "list"
  | "grid"
  | "detail"
  | "form"
  | "confirm"
  | "panel"
  | "date"
  | "menu"
  | "calendar"
  | "alert"
  | "card"
  | "settings";

export type Intent =
  | "run"
  | "run-second"
  | "next"
  | "previous"
  | "next-page"
  | "previous-page"
  | "first"
  | "last"
  | "left"
  | "right"
  | "pick-visible"
  | "more"
  | "leave"
  | "undo"
  | "open-choice"
  | "next-part"
  | "previous-part"
  | "next-month"
  | "previous-month";

/** What has the keyboard focus. A `choice` is a row that is selected by its
 * focus, and only the rules above run it. */
export type Focus = "line" | "lines" | "control" | "choice" | "nothing";

/** What one key does right now. */
export type Decision =
  /** The interface does this. */
  | { kind: "intent"; intent: Intent; number: number }
  /** It belongs to the text field, the focused control or scrolling. */
  | { kind: "native" }
  /** An input method is composing and owns every key. */
  | { kind: "composing" }
  /** The system or the app menu uses it, such as Alt+F4. */
  | { kind: "system" }
  /** Nothing happens, so that the web view does not reload, print or search. */
  | { kind: "nothing" };

const moving: Record<string, Intent> = {
  down: "next",
  up: "previous",
  "page-down": "next-page",
  "page-up": "previous-page",
  "main+down": "last",
  "main+up": "first",
  "main+end": "last",
  "main+home": "first",
};
const parts: Record<string, Intent> = { f6: "next-part", "shift+f6": "previous-part" };
const view: Record<string, Intent> = {
  enter: "run",
  "main+enter": "run-second",
  "main+k": "more",
  "main+z": "undo",
  escape: "leave",
  ...parts,
};
const choices: Record<string, Intent> = {
  enter: "run",
  down: "next",
  up: "previous",
  escape: "leave",
};

/** Every key that the interface uses itself. `main` is Command on a Mac and
 * Ctrl on Windows. `rest` below decides about all the others. */
export const rules: Record<Place, Record<string, Intent>> = {
  search: {
    enter: "run",
    ...moving,
    ...Object.fromEntries(Array.from({ length: 9 }, (_, i) => [`main+${i + 1}`, "pick-visible"])),
    tab: "more",
    "main+k": "more",
    "main+z": "undo",
    escape: "leave",
    ...parts,
  },
  list: { ...view, ...moving, tab: "more", "option+down": "open-choice" },
  grid: {
    ...view,
    ...moving,
    left: "left",
    right: "right",
    tab: "more",
    "option+down": "open-choice",
  },
  detail: view,
  // Enter makes a new line in a field with several lines, so the main key with
  // Enter submits from everywhere.
  form: { ...view, "main+enter": "run", down: "next", up: "previous" },
  confirm: { ...choices, ...parts },
  panel: {
    ...choices,
    "page-down": "next-page",
    "page-up": "previous-page",
    left: "left",
    right: "right",
    "main+k": "leave",
    tab: "leave",
    "shift+tab": "leave",
  },
  // It asks for a date in the place of the panel.
  date: {
    enter: "run",
    "main+enter": "run",
    escape: "leave",
    tab: "next-part",
    "shift+tab": "previous-part",
  },
  menu: {
    ...choices,
    "page-down": "next-page",
    "page-up": "previous-page",
    tab: "run",
  },
  calendar: {
    ...choices,
    left: "left",
    right: "right",
    home: "first",
    end: "last",
    "page-down": "next-month",
    "page-up": "previous-month",
  },
  alert: choices,
  card: choices,
  settings: parts,
};

/** The one place that decides what a key does. `cannot` says that what the key
 * means here is not possible right now. */
export function decide(
  place: Place,
  press: Press,
  focus: Focus,
  system: System,
  composing: boolean,
  cannot = false,
): Decision {
  if (composing) return { kind: "composing" };
  const known = press.typesWithAlt ? undefined : rules[place][nameOf(press, system)];
  const intent = cannot ? undefined : known;
  if (intent && !belongsToFocus(press, focus)) {
    return { kind: "intent", intent, number: Number(press.key) || 0 };
  }
  return rest(press, focus, system);
}

/** The combination as the table above writes it. */
export function nameOf(press: Press, system: System): string {
  const main = mainModifier(system);
  const held = [
    press.held.has(main) ? "main" : undefined,
    ...(["control", "option", "command", "windows"] as const).filter(
      (modifier) => modifier !== main && press.held.has(modifier),
    ),
    press.held.has("shift") ? "shift" : undefined,
  ];
  return [...held.filter((name) => name !== undefined), press.key].join("+");
}

/** Enter and the arrows of a control that uses them itself. */
function belongsToFocus({ key, held }: Press, focus: Focus): boolean {
  if (held.size > 0) return false;
  if (focus === "control") return key === "enter" || key === "space";
  return focus === "lines" && ["enter", "up", "down", "left", "right"].includes(key);
}

const editing = new Set(["a", "c", "v", "x", "y", "z"]);
const caret = new Set(["left", "right", "home", "end", "up", "down", "backspace", "delete"]);
const scrolling = new Set(["up", "down", "page-up", "page-down", "home", "end", "space"]);
// Text keys that every Mac field knows.
const macCaret = new Set(["a", "b", "d", "e", "f", "h", "k", "n", "p", "t", "y"]);
const systemKeys: Record<System, Set<string>> = {
  macos: new Set(["main+q", "main+w", "main+h", "main+m", "main+,", "main+option+h", "main+tab"]),
  windows: new Set(["option+f4", "option+space", "option+tab", "main+escape"]),
};

function rest(press: Press, focus: Focus, system: System): Decision {
  const { key, held } = press;
  const name = nameOf(press, system);
  if (systemKeys[system].has(name) || held.has("windows")) return { kind: "system" };
  if (key === "tab" && !held.has("control") && !held.has("option") && !held.has("command")) {
    return { kind: "native" };
  }
  if (focus === "control") {
    const pressed = held.size === 0 && (key === "enter" || key === "space");
    return { kind: pressed || (caret.has(key) && held.size === 0) ? "native" : "nothing" };
  }
  const main = held.has(mainModifier(system));
  if (focus === "choice" && key === "space") return { kind: "nothing" };
  if (focus === "choice" || focus === "nothing") {
    if (scrolling.has(key) && !main) return { kind: "native" };
    return { kind: main && (key === "c" || key === "a") ? "native" : "nothing" };
  }
  if (press.typesWithAlt) return { kind: "native" };
  if (main) return { kind: editing.has(key) || caret.has(key) ? "native" : "nothing" };
  if (caret.has(key)) {
    // Windows uses Alt with Left and Right to go back in a browser.
    return { kind: system === "windows" && held.has("option") ? "nothing" : "native" };
  }
  if (held.has("control") || held.has("option")) {
    return { kind: system === "macos" && macCaret.has(key) ? "native" : "nothing" };
  }
  if (key === "enter") return { kind: focus === "lines" ? "native" : "nothing" };
  if (key === "page-up" || key === "page-down") {
    return { kind: focus === "lines" ? "native" : "nothing" };
  }
  if (key === "" || key === "escape" || /^f\d+$/.test(key)) return { kind: "nothing" };
  return { kind: "native" };
}
