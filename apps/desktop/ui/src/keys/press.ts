import type { KeyCombo, Modifier, System } from "@sneck/contracts";

/** One key going down, in the names that `KeyCombo` uses. */
export interface Press {
  key: string;
  held: ReadonlySet<Modifier>;
  /** The key is still down from before. */
  repeat: boolean;
  /** The key types a character that needs AltGr or Option. */
  typesWithAlt: boolean;
}

const named: Record<string, string> = {
  " ": "space",
  Enter: "enter",
  Tab: "tab",
  Escape: "escape",
  Backspace: "backspace",
  Delete: "delete",
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
  Home: "home",
  End: "end",
  PageUp: "page-up",
  PageDown: "page-down",
};

// Where a key sits on a US keyboard. Used when the character says nothing, as
// with a Cyrillic layout, or was changed by Shift or Option.
const byPlace: Record<string, string> = {
  Backquote: "`",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
};

function fromPlace(code: string): string | undefined {
  const letter = /^Key([A-Z])$/.exec(code)?.[1];
  if (letter) return letter.toLowerCase();
  return /^(?:Digit|Numpad)(\d)$/.exec(code)?.[1] ?? byPlace[code];
}

/** Whether an input method owns this key. WebKit reports the key that ends the
 * composition after `compositionend`, and only its old key code tells. */
export function isComposing(event: KeyboardEvent): boolean {
  return event.isComposing || event.keyCode === 229 || event.key === "Dead";
}

/** Nothing for a key that is only held, such as Shift. */
export function readPress(event: KeyboardEvent, system: System): Press | undefined {
  const { key, code } = event;
  if (["Shift", "Control", "Alt", "Meta", "CapsLock", "AltGraph", "Fn"].includes(key)) {
    return undefined;
  }
  const held = new Set<Modifier>();
  if (event.metaKey) held.add(system === "macos" ? "command" : "windows");
  if (event.ctrlKey) held.add("control");
  if (event.altKey) held.add("option");
  if (event.shiftKey) held.add("shift");
  const base = { held, repeat: event.repeat };

  const name = named[key] ?? (/^F\d+$/.test(key) ? key.toLowerCase() : undefined);
  if (name) return { ...base, key: name, typesWithAlt: false };
  if ([...key].length !== 1) return { ...base, key: "", typesWithAlt: false };

  // Windows reports AltGr as Ctrl and Alt together.
  const typesWithAlt =
    event.getModifierState("AltGraph") ||
    (system === "macos" && event.altKey && !event.metaKey && !event.ctrlKey);
  const plain = /^[\x21-\x7e]$/.test(key) && !event.altKey;
  const letter = /^[a-zA-Z]$/.test(key);
  const character = plain && (letter || !event.shiftKey) ? key.toLowerCase() : fromPlace(code);
  return { ...base, key: character ?? key.toLowerCase(), typesWithAlt };
}

/** Whether exactly these keys are down. */
export function matches(press: Press, combo: KeyCombo): boolean {
  return (
    press.key === combo.key &&
    press.held.size === combo.held.length &&
    combo.held.every((modifier) => press.held.has(modifier))
  );
}

/** The key that starts a shortcut: Command on a Mac and Ctrl on Windows. */
export function mainModifier(system: System): Modifier {
  return system === "macos" ? "command" : "control";
}

const macSymbols: Record<Modifier, string> = {
  control: "\u2303",
  option: "\u2325",
  shift: "\u21e7",
  command: "\u2318",
  windows: "Win",
};
const words: Record<System, Record<Modifier, string>> = {
  macos: {
    control: "Control",
    option: "Option",
    shift: "Shift",
    command: "Command",
    windows: "Windows",
  },
  windows: {
    control: "Ctrl",
    option: "Alt",
    shift: "Shift",
    command: "Command",
    windows: "Win",
  },
};
const order: Modifier[] = ["control", "option", "shift", "command", "windows"];
const keyWords: Record<string, string> = {
  escape: "Esc",
  up: "Up",
  down: "Down",
  left: "Left",
  right: "Right",
  "page-up": "Page Up",
  "page-down": "Page Down",
};

/** A combination in words, for reading aloud and for Windows. */
export function comboWords(combo: KeyCombo, system: System): string {
  const key = keyWords[combo.key] ?? combo.key.charAt(0).toUpperCase() + combo.key.slice(1);
  return [...heldInOrder(combo).map((modifier) => words[system][modifier]), key].join("+");
}

/** The same as it is printed on the keys. */
export function comboLabel(combo: KeyCombo, system: System): string {
  if (system === "windows" || combo.held.length === 0) return comboWords(combo, system);
  const key = comboWords({ held: [], key: combo.key }, system);
  const symbols = heldInOrder(combo).map((modifier) => macSymbols[modifier]);
  return symbols.join("") + (key.length > 1 ? " " : "") + key;
}

function heldInOrder(combo: KeyCombo): Modifier[] {
  return order.filter((modifier) => combo.held.includes(modifier));
}
