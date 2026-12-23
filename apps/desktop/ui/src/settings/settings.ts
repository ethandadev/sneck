import type { AllSettings, Json, Look, Problem, Settings } from "@sneck/contracts";
import type { Link } from "../core/link";
import { Peer, problemOf } from "../core/peer";
import { applyLook } from "../core/system";

type Key = keyof Settings;

/** Reads the settings and saves each change at once. */
export class SettingsModel {
  state: "loading" | "ready" | "failed" = "loading";
  problem: Problem | undefined;
  values: Partial<Settings> = {};
  /** What is wrong in the file, by key. */
  problems: { [key: string]: string | undefined } = {};
  readonly saving = new Set<Key>();
  /** Changes that did not work, with a way to try them again. */
  readonly failed = new Map<Key, { problem: Problem; retry: () => void }>();
  readonly #peer: Peer;
  readonly #watchers = new Set<() => void>();
  #version = 0;
  #isStarted = false;

  constructor(link: Link) {
    this.#peer = new Peer(link);
    this.#peer.on("window.look-changed", ({ look }: { look: Look }) => applyLook(look));
  }

  readonly subscribe = (watcher: () => void): (() => void) => {
    this.#watchers.add(watcher);
    return () => this.#watchers.delete(watcher);
  };
  readonly version = (): number => this.#version;

  async load(): Promise<void> {
    this.state = "loading";
    this.problem = undefined;
    this.#changed();
    try {
      if (!this.#isStarted) await this.#peer.start();
      this.#isStarted = true;
      this.#take(await this.#peer.request("settings.read", {}));
      this.state = "ready";
    } catch (error) {
      this.state = "failed";
      this.problem = problemOf(error);
    }
    this.#changed();
  }

  /** Shows the new value at once and brings the old one back if it could not
   * be saved. */
  async change<K extends Key>(key: K, value: Settings[K]): Promise<void> {
    const before = this.values[key];
    this.values = { ...this.values, [key]: value };
    this.failed.delete(key);
    this.saving.add(key);
    this.#changed();
    try {
      this.#take(await this.#peer.request("settings.change", { key, value: value as Json }));
    } catch (error) {
      this.values = { ...this.values, [key]: before };
      const retry = () => void this.change(key, value);
      this.failed.set(key, { problem: problemOf(error), retry });
    }
    this.saving.delete(key);
    this.#changed();
  }

  #take({ values, problems }: AllSettings): void {
    this.values = values as Partial<Settings>;
    this.problems = problems;
  }

  #changed(): void {
    this.#version += 1;
    for (const watcher of [...this.#watchers]) watcher();
  }
}
