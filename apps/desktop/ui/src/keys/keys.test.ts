import type { Modifier, System } from "@sneck/contracts";
import { describe, expect, test } from "vitest";
import { comboLabel, comboWords, isComposing, matches, readPress } from "./press";
import { decide, type Focus, nameOf, type Place, rules } from "./rules";

const systems: System[] = ["macos", "windows"];
const places = Object.keys(rules) as Place[];
const focuses: Focus[] = ["line", "lines", "control", "choice", "nothing"];
const letters = [..."abcdefghijklmnopqrstuvwxyz0123456789`-=[]\\;',./"];
const special = [
  ["Enter", "Enter"],
  ["Tab", "Tab"],
  ["Escape", "Escape"],
  ["Backspace", "Backspace"],
  ["Delete", "Delete"],
  ["ArrowUp", "ArrowUp"],
  ["ArrowDown", "ArrowDown"],
  ["ArrowLeft", "ArrowLeft"],
  ["ArrowRight", "ArrowRight"],
  ["Home", "Home"],
  ["End", "End"],
  ["PageUp", "PageUp"],
  ["PageDown", "PageDown"],
  [" ", "Space"],
  ["ContextMenu", "ContextMenu"],
  ["BrowserBack", "BrowserBack"],
  ...Array.from({ length: 12 }, (_, i) => [`F${i + 1}`, `F${i + 1}`]),
] as [string, string][];
const keys: [string, string][] = [...letters.map((l): [string, string] => [l, ""]), ...special];

function down(key: string, code = "", init: KeyboardEventInit = {}): KeyboardEvent {
  return new KeyboardEvent("keydown", { key, code, ...init });
}

/** All sixteen ways to hold the four modifiers. */
const holds = Array.from({ length: 16 }, (_, bits) => ({
  ctrlKey: (bits & 1) > 0,
  altKey: (bits & 2) > 0,
  shiftKey: (bits & 4) > 0,
  metaKey: (bits & 8) > 0,
}));

describe.each(systems)("on %s", (system) => {
  /** Everything that can be pressed, with the words for a failure. */
  const presses = keys.flatMap(([key, code]) =>
    holds.map((held) => {
      const press = readPress(down(key, code, held), system);
      if (!press) throw new Error(`${key} is no press`);
      return { press, words: `${key} ${JSON.stringify(held)}` };
    }),
  );
  /** What happens for each press in each place that is not among the expected. */
  const others = (isComposed: boolean, expected: string[]) => {
    const found: string[] = [];
    for (const place of places) {
      for (const focus of focuses) {
        for (const { press, words } of presses) {
          const { kind } = decide(place, press, focus, system, isComposed);
          if (!expected.includes(kind)) found.push(`${place} ${focus} ${words}: ${kind}`);
        }
      }
    }
    return found;
  };

  test("every key has a rule in every place and with every focus", () => {
    expect(presses).toHaveLength(keys.length * 16);
    expect(others(false, ["intent", "native", "system", "nothing"])).toEqual([]);
  });

  test("no key does anything while an input method composes", () => {
    expect(others(true, ["composing"])).toEqual([]);
  });

  // What a web view would do with these is not what this window is for.
  test.each(["r", "p", "f", "g", "n", "o", "s", "t", "u", "j", "l", "=", "-", "0"])(
    "the browser gets no %s with the main key",
    (key) => {
      const main = system === "macos" ? { metaKey: true } : { ctrlKey: true };
      const press = readPress(down(key, "", main), system);
      if (!press) throw new Error("no press");
      for (const place of places) {
        for (const focus of focuses) {
          expect(decide(place, press, focus, system, false).kind).toBe("nothing");
        }
      }
    },
  );

  test("F5, F7 and Backspace do not reach the browser outside of a field", () => {
    for (const key of ["F5", "F7", "Backspace"]) {
      const press = readPress(down(key, key), system);
      if (!press) throw new Error("no press");
      for (const place of places) {
        expect(decide(place, press, "nothing", system, false).kind).toBe("nothing");
      }
    }
  });

  test("Enter belongs to the button that has the keyboard", () => {
    const enter = readPress(down("Enter", "Enter"), system);
    if (!enter) throw new Error("no press");
    expect(decide("search", enter, "line", system, false)).toMatchObject({ intent: "run" });
    expect(decide("form", enter, "control", system, false).kind).toBe("native");
    expect(decide("form", enter, "lines", system, false).kind).toBe("native");
    expect(decide("card", enter, "choice", system, false)).toMatchObject({ intent: "run" });
    // Space would press the row that has the focus.
    const space = readPress(down(" ", "Space"), system);
    if (!space) throw new Error("no press");
    expect(decide("card", space, "choice", system, false).kind).toBe("nothing");
  });

  test("the main key with a digit says which row", () => {
    const main = system === "macos" ? { metaKey: true } : { ctrlKey: true };
    const press = readPress(down("3", "Digit3", main), system);
    if (!press) throw new Error("no press");
    expect(decide("search", press, "line", system, false)).toEqual({
      kind: "intent",
      intent: "pick-visible",
      number: 3,
    });
  });
});

describe("reading a key", () => {
  test("a composition owns its keys, also the one that ends it in WebKit", () => {
    expect(isComposing(down("Enter", "Enter", { isComposing: true }))).toBe(true);
    expect(isComposing(new KeyboardEvent("keydown", { key: "Enter", keyCode: 229 }))).toBe(true);
    expect(isComposing(down("Dead", "Quote"))).toBe(true);
    expect(isComposing(down("Enter", "Enter"))).toBe(false);
  });

  test("a held modifier alone is no press", () => {
    for (const key of ["Shift", "Control", "Alt", "Meta", "CapsLock", "AltGraph"]) {
      expect(readPress(down(key), "macos")).toBeUndefined();
    }
  });

  test("letters of other alphabets go by their place", () => {
    const press = readPress(down("л", "KeyK", { metaKey: true }), "macos");
    expect(press && nameOf(press, "macos")).toBe("main+k");
  });

  test("a letter goes by what it types where the layout is Latin", () => {
    // The key right of Tab types an "a" on a French keyboard.
    const press = readPress(down("a", "KeyQ", { ctrlKey: true }), "windows");
    expect(press && nameOf(press, "windows")).toBe("main+a");
  });

  test("AltGr and Option type characters and run nothing", () => {
    const euro = readPress(down("€", "KeyE", { ctrlKey: true, altKey: true, modifierAltGraph: true }), "windows");
    expect(euro?.typesWithAlt).toBe(true);
    expect(euro && decide("search", euro, "line", "windows", false).kind).toBe("native");
    const at = readPress(down("∂", "KeyD", { altKey: true }), "macos");
    expect(at?.typesWithAlt).toBe(true);
    expect(at && decide("search", at, "line", "macos", false).kind).toBe("native");
  });

  test("a combination matches only with exactly its keys", () => {
    const press = readPress(down("C", "KeyC", { metaKey: true, shiftKey: true }), "macos");
    if (!press) throw new Error("no press");
    const held: Modifier[] = ["shift", "command"];
    expect(matches(press, { held, key: "c" })).toBe(true);
    expect(matches(press, { held: ["command"], key: "c" })).toBe(false);
    expect(matches(press, { held: [...held, "option"], key: "c" })).toBe(false);
  });

  test("combinations have words and a label", () => {
    const combo = { held: ["command", "shift"] as Modifier[], key: "enter" };
    expect(comboLabel(combo, "macos")).toBe("⇧⌘ Enter");
    expect(comboWords(combo, "macos")).toBe("Shift+Command+Enter");
    expect(comboLabel({ held: ["control"], key: "k" }, "windows")).toBe("Ctrl+K");
  });
});
