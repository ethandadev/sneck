import "../../../apps/desktop/ui/src/entry/launcher";
import type { Look } from "../../../packages/contracts/src/index";
import type { FakeCore } from "../../../apps/desktop/ui/src/fake/core";
import "./glass.css";
import { makeControls } from "./controls";
import { finish } from "./done";

/** What the page is told, together with the look that the launcher decided. */
export interface Wish {
  order: number;
  look: Look;
  /** False shows nothing but the ground of the page, to measure it. */
  words: boolean;
}

declare global {
  /** Put there by the entry of the interface. */
  var fake: FakeCore;
  var glass: {
    show(wish: Wish): void;
    press(keys: string[], order: number): void;
  };
}

const root = document.documentElement;

globalThis.glass = {
  show({ order, look, words }) {
    root.dataset.ground = look.material;
    root.dataset.words = String(words);
    fake.notify("window.look-changed", { look });
    void finish(order);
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
};
document.body.append(makeControls());
