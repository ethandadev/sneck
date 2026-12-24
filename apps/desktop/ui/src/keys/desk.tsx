import type { System } from "@sneck/contracts";
import {
  createContext,
  type ReactNode,
  use,
  useEffect,
  useLayoutEffect,
  useRef,
  useSyncExternalStore,
} from "react";
import { useSurroundings } from "../core/system";
import { isComposing, type Press, readPress } from "./press";
import { decide, type Focus, type Intent, nameOf, type Place, rules } from "./rules";

/** Something on the screen that takes keys. The highest one gets all of them. */
export interface Layer {
  place: Place;
  /** Does what the key means here. False if it cannot right now, and then the
   * key is treated as one without a meaning. */
  act(intent: Intent, press: Press, number: number): boolean;
  /** Gets every combination that the rules leave free. */
  combo?(press: Press): boolean;
}

const heights: Record<Place, number> = {
  search: 0,
  list: 0,
  grid: 0,
  detail: 0,
  form: 0,
  confirm: 0,
  card: 0,
  settings: 0,
  panel: 1,
  date: 1,
  menu: 2,
  calendar: 2,
  alert: 3,
};

/** The only listener for keys in a window. */
export class Desk {
  system: System = "macos";
  readonly #layers: { current: Layer }[] = [];
  readonly #messages: { current: Layer["combo"] }[] = [];
  readonly #watchers = new Set<() => void>();

  readonly subscribe = (watcher: () => void): (() => void) => {
    this.#watchers.add(watcher);
    return () => this.#watchers.delete(watcher);
  };
  readonly isCovered = (): boolean =>
    this.#layers.some(({ current }) => heights[current.place] > 0);

  /** The keys on the buttons of a message. */
  addMessage(combo: { current: Layer["combo"] }): () => void {
    this.#messages.push(combo);
    return () => {
      this.#messages.splice(this.#messages.indexOf(combo), 1);
    };
  }

  add(layer: { current: Layer }): () => void {
    this.#layers.push(layer);
    this.#changed();
    return () => {
      this.#layers.splice(this.#layers.indexOf(layer), 1);
      this.#changed();
    };
  }

  #changed(): void {
    for (const watcher of [...this.#watchers]) watcher();
  }

  #top(): Layer | undefined {
    let top: Layer | undefined;
    for (const { current } of this.#layers) {
      if (!top || heights[current.place] >= heights[top.place]) top = current;
    }
    return top;
  }

  readonly keyDown = (event: KeyboardEvent): void => {
    const layer = this.#top();
    const press = readPress(event, this.system);
    if (!layer || !press) return;
    const composing = isComposing(event);
    const focus = focusOf(document.activeElement);
    let decision = decide(layer.place, press, focus, this.system, composing);
    if (decision.kind === "intent") {
      if (layer.act(decision.intent, press, decision.number)) {
        event.preventDefault();
        event.stopPropagation();
        return;
      }
      decision = decide(layer.place, press, focus, this.system, composing, true);
    } else if (!composing && this.#isFree(layer, press) && this.#runCombo(layer, press)) {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    if (decision.kind === "nothing") event.preventDefault();
  };

  #runCombo(layer: Layer, press: Press): boolean {
    const isOnTop = heights[layer.place] === 0 && layer.place !== "confirm";
    const isTaken = isOnTop && this.#messages.some(({ current }) => current?.(press));
    return isTaken || layer.combo?.(press) === true;
  }

  #isFree(layer: Layer, press: Press): boolean {
    const typed = press.typesWithAlt && this.system === "windows";
    return !typed && !(nameOf(press, this.system) in rules[layer.place]);
  }
}

/** Which kind of element has the keyboard. */
export function focusOf(element: Element | null): Focus {
  if (element instanceof HTMLTextAreaElement) return "lines";
  if (element instanceof HTMLInputElement) return element.type === "checkbox" ? "control" : "line";
  // The button of an open list. The list has its own rules, and pressing the
  // button would only close it.
  if (element?.role === "combobox" && element.ariaExpanded === "true") return "choice";
  if (element instanceof HTMLButtonElement || element instanceof HTMLAnchorElement) {
    return element.dataset.choice === undefined ? "control" : "choice";
  }
  return "nothing";
}

const DeskContext = createContext<Desk | undefined>(undefined);

export function KeyDesk({ children }: { children: ReactNode }) {
  const { system } = useSurroundings();
  const desk = useRef<Desk>(undefined);
  desk.current ??= new Desk();
  const current = desk.current;
  current.system = system;
  useEffect(() => {
    window.addEventListener("keydown", current.keyDown, { capture: true });
    return () => window.removeEventListener("keydown", current.keyDown, { capture: true });
  }, [current]);
  return <DeskContext value={current}>{children}</DeskContext>;
}

const never = () => () => {};
const no = () => false;

/** Whether something such as a menu lies on the page and has its keys. Enter
 * means something else then, so no bar of the page may be solid. */
export function useIsCovered(): boolean {
  const desk = use(DeskContext);
  return useSyncExternalStore(desk?.subscribe ?? never, desk?.isCovered ?? no);
}

/** Runs the keys that a message shows on its buttons, while no menu and no
 * question lies on top. */
export function useMessageKeys(combo: (press: Press) => boolean): void {
  const desk = use(DeskContext);
  const current = useRef<Layer["combo"]>(combo);
  useLayoutEffect(() => {
    current.current = combo;
  });
  useLayoutEffect(() => desk?.addMessage(current), [desk]);
}

/** Takes keys for as long as the component is there and `active`. */
export function useKeys(layer: Layer, active = true): void {
  const desk = use(DeskContext);
  const current = useRef(layer);
  useLayoutEffect(() => {
    current.current = layer;
  });
  useLayoutEffect(() => (active ? desk?.add(current) : undefined), [desk, active]);
}
