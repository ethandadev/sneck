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
  readonly saving = new Map<Key, { value: Settings[Key] }>();
  /** Changes that did not work, with a way to try them again. */
  readonly failed = new Map<Key, { problem: Problem; retry: () => void }>();
  readonly #peer: Peer;
  readonly #watchers = new Set<() => void>();
  #saved: Partial<Settings> = {};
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
    const change = { value };
    this.saving.set(key, change);
    this.failed.delete(key);
    this.#combine();
    // A newer change of the same setting decides about it alone.
    const isNewest = () => this.saving.get(key) === change;
    try {
      const all = await this.#peer.request("settings.change", { key, value: value as Json });
      if (isNewest()) this.saving.delete(key);
      this.#take(all);
    } catch (error) {
      if (!isNewest()) return;
      this.saving.delete(key);
      const retry = () => void this.change(key, value);
      this.failed.set(key, { problem: problemOf(error), retry });
      this.#combine();
    }
  }

  #take({ values, problems }: AllSettings): void {
    this.#saved = values as Partial<Settings>;
    this.problems = problems;
    this.#combine();
  }

  /** Shows what is saved, and over it what is being saved. */
  #combine(): void {
    const changes = [...this.saving].map(([key, { value }]) => [key, value]);
    this.values = { ...this.#saved, ...Object.fromEntries(changes) };
    this.#changed();
  }

  #changed(): void {
    this.#version += 1;
    for (const watcher of [...this.#watchers]) watcher();
  }
}
