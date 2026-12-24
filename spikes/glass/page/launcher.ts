import "../../../apps/desktop/ui/src/entry/launcher";
import type { FakeCore } from "../../../apps/desktop/ui/src/fake/core";
import "./glass.css";
import { type Controls, makeControls, makeSwatches } from "./controls";
import { finish } from "./done";

/** What the window stands on, and what the page draws on it. */
export interface Wish {
  order: number;
  theme: "light" | "dark";
  /** Glass leaves the page clear. Solid is what every other system gets. */
  ground: "glass" | "solid";
  /** How much of the page's own ground color lies between glass and text. */
  cover: number;
  /** False shows the material alone, to measure it. */
  words: boolean;
  controls: Controls;
  /** The effects that WebKit knows, side by side. */
  swatches: boolean;
  row: "solid" | "soft";
  /** How far the list is scrolled. */
  scroll: number;
}

declare global {
  /** Put there by the entry of the interface. */
  var fake: FakeCore;
  var glass: {
    show(wish: Wish): void;
    press(keys: string[], order: number): void;
    type(text: string, order: number): void;
    /** Whether WebKit takes the effect that is not meant for web pages. */
    knows(effect: string): boolean;
  };
}

const root = document.documentElement;
const controls = makeControls();
const swatches = makeSwatches();

globalThis.glass = {
  show(wish) {
    root.dataset.ground = wish.ground;
    root.dataset.words = String(wish.words);
    root.dataset.row = wish.row;
    root.dataset.controls = wish.controls;
    root.style.setProperty("--cover", `${wish.cover * 100}%`);
    fake.notify("window.look-changed", {
      look: { theme: wish.theme, scheduled: false, reduced_motion: true, more_contrast: false },
    });
    controls.hidden = !wish.words || wish.controls === "none" || wish.controls === "native";
    swatches.hidden = !wish.swatches;
    const list = document.querySelector(".rows");
    if (list) list.scrollTop = wish.scroll;
    void finish(wish.order);
  },
  press(keys, order) {
    for (const key of keys) {
      const target = document.activeElement ?? document.body;
      for (const type of ["keydown", "keyup"]) {
        target.dispatchEvent(new KeyboardEvent(type, { key, code: key, bubbles: true, cancelable: true }));
      }
    }
    void finish(order);
  },
  type(text, order) {
    const field = document.querySelector<HTMLInputElement>(".search-field");
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
    if (field) {
      set?.call(field, text);
      field.dispatchEvent(new Event("input", { bubbles: true }));
    }
    void finish(order);
  },
  knows: (effect) => CSS.supports("-apple-visual-effect", effect),
};
document.body.append(swatches, controls);
