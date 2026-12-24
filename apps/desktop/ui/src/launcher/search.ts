import type {
  FailedSource,
  Generation,
  ItemKey,
  Problem,
  Row,
  SearchQuery,
  SearchResults,
} from "@sneck/contracts";
import { problemOf } from "../core/peer";

/** A key that was pressed before the results for the last typing were there
 * waits for them, but not longer than this. */
export const PATIENCE_MS = 1000;

export interface SearchHost {
  nextGeneration(): Generation;
  ask(query: SearchQuery, signal: AbortSignal): Promise<SearchResults>;
  now(): number;
}

/** The main search: what is typed, what was found and what is selected. */
export class SearchModel {
  text = "";
  /** The item whose other actions are shown instead of results. */
  inside: Row | undefined;
  rows: readonly Row[] = [];
  waitingFor: readonly string[] = [];
  failed: readonly FailedSource[] = [];
  /** The whole search did not work. */
  problem: Problem | undefined;
  /** The results the rows came with. */
  generation: Generation = 0;
  revision = 0;
  selected: ItemKey | undefined;
  /** Goes up when the person moved the selection. */
  moves = 0;
  /** The last move was a single press of an arrow. */
  eases = false;

  readonly #host: SearchHost;
  readonly #watchers = new Set<() => void>();
  #version = 0;
  #asked: Generation = 0;
  #stop: AbortController | undefined;
  #waiting: { run: () => void; at: number }[] = [];
  #before: { text: string; selected: ItemKey | undefined } | undefined;
  /** The row to come back to, if the next results still have it. */
  #returnsTo: ItemKey | undefined;
  #found: { rows: readonly Row[]; selected: ItemKey | undefined; place: number } = {
    rows: [],
    selected: undefined,
    place: -1,
  };

  constructor(host: SearchHost) {
    this.#host = host;
  }

  readonly subscribe = (watcher: () => void): (() => void) => {
    this.#watchers.add(watcher);
    return () => this.#watchers.delete(watcher);
  };
  readonly version = (): number => this.#version;

  /** The rows answer what is typed now. */
  get isCurrent(): boolean {
    return this.generation === this.#asked && this.problem === undefined;
  }

  /** Where the selected row stands, or -1. There can be very many rows, so it
   * looks for it only once. */
  get place(): number {
    const { rows, selected } = this;
    if (this.#found.rows !== rows || this.#found.selected !== selected) {
      const place = rows.findIndex((row) => row.key === selected);
      this.#found = { rows, selected, place };
    }
    return this.#found.place;
  }

  get selectedRow(): Row | undefined {
    return this.rows[this.place];
  }

  type(text: string): void {
    this.text = text;
    this.#ask();
  }

  /** Shows what else can be done with the selected row. */
  enter(): boolean {
    const row = this.selectedRow;
    if (!row?.has_more || this.inside) return false;
    this.#before = { text: this.text, selected: row.key };
    this.inside = row;
    this.text = "";
    this.#ask();
    return true;
  }

  /** Goes back to the results. False if they are already there. */
  leave(): boolean {
    if (!this.inside) return false;
    this.inside = undefined;
    this.text = this.#before?.text ?? "";
    this.#ask();
    this.selected = this.#before?.selected;
    this.#returnsTo = this.selected;
    this.#before = undefined;
    this.#changed();
    return true;
  }

  retry(): void {
    this.#ask();
  }

  /** Forgets everything, so that nothing is on the screen when the window comes
   * back, and no late answer brings it back. */
  clear(text = ""): void {
    this.inside = undefined;
    this.#before = undefined;
    this.rows = [];
    this.waitingFor = [];
    this.failed = [];
    this.selected = undefined;
    this.type(text);
  }

  /** Empties the field and keeps the rows until the new ones are there. */
  empty(toTop: boolean): void {
    if (toTop) this.selected = undefined;
    this.type("");
  }

  receive(results: SearchResults): void {
    if (results.generation !== this.#asked) return;
    const isFirst = this.generation !== results.generation;
    if (!isFirst && results.revision <= this.revision) return;
    this.generation = results.generation;
    this.revision = results.revision;
    this.rows = results.rows;
    this.waitingFor = results.waiting_for;
    this.failed = results.failed;
    this.problem = undefined;
    const isThere = this.rows.some((row) => row.key === this.selected);
    const isBack = isThere && this.#returnsTo === this.selected;
    if (isFirst) this.#returnsTo = undefined;
    if (isFirst && !isBack && !(isThere && this.text === "")) {
      // An empty field runs nothing by itself.
      const isAsking = this.text !== "" || this.inside !== undefined;
      this.selected = isAsking ? this.rows[0]?.key : undefined;
      this.eases = false;
    } else if (!isThere) {
      // Another row in the same place is not what the person had in mind.
      this.selected = undefined;
    }
    this.#changed();
    if (isFirst) this.#catchUp();
  }

  /** Runs something that depends on the rows, at once or as soon as they
   * belong to what is typed. */
  whenCurrent(run: () => void): void {
    if (this.isCurrent) run();
    else if (this.problem === undefined) this.#waiting.push({ run, at: this.#host.now() });
  }

  select(key: ItemKey, eases = false): void {
    if (this.selected === key) return;
    this.selected = key;
    this.eases = eases;
    this.#changed();
  }

  /** Moves by some rows. From nothing it starts at the end it comes from. */
  move(step: number, eases: boolean): void {
    const last = this.rows.length - 1;
    const now = this.place;
    const start = step > 0 ? 0 : last;
    this.#moveTo(now === -1 ? start : Math.min(last, Math.max(0, now + step)), eases);
  }

  moveToEnd(end: "first" | "last"): void {
    this.#moveTo(end === "first" ? 0 : this.rows.length - 1, false);
  }

  #moveTo(place: number, eases: boolean): void {
    const { rows } = this;
    const row = rows[place];
    if (!row) return;
    this.selected = row.key;
    this.#found = { rows, selected: row.key, place };
    this.eases = eases;
    this.moves += 1;
    this.#changed();
  }

  #ask(): void {
    this.#stop?.abort();
    const stop = new AbortController();
    this.#stop = stop;
    // Keys for the results of an older text mean nothing for the new ones.
    this.#waiting = [];
    this.#returnsTo = undefined;
    this.problem = undefined;
    const generation = this.#host.nextGeneration();
    this.#asked = generation;
    const query = { generation, text: this.text, inside: this.inside?.key ?? null };
    this.#host.ask(query, stop.signal).then(
      (results) => this.receive(results),
      (error: unknown) => {
        if (generation !== this.#asked) return;
        const problem = problemOf(error);
        if (problem.code === "cancelled") return;
        this.problem = problem;
        this.#waiting = [];
        this.#changed();
      },
    );
    this.#changed();
  }

  /** Runs what was pressed for these rows. If one of the keys asks for other
   * rows, those after it wait for them. */
  #catchUp(): void {
    const waiting = this.#waiting;
    this.#waiting = [];
    while (this.isCurrent) {
      const next = waiting.shift();
      if (!next) return;
      if (this.#host.now() - next.at <= PATIENCE_MS) next.run();
    }
    this.#waiting = waiting;
  }

  #changed(): void {
    this.#version += 1;
    for (const watcher of [...this.#watchers]) watcher();
  }
}
