import {
  APPROVAL_LIFETIME_MS,
  CARD_DEAF_MS,
  HOLD_MS,
  INTERFACE_LIMIT,
  type InterfaceNotices,
  type InterfaceRequests,
  type PictureSource,
  type Problem,
  PROTOCOL,
} from "@sneck/contracts";
import type { Link } from "../core/link";

type RequestName = keyof InterfaceRequests;
type NoticeName = keyof InterfaceNotices;
type Window = Exclude<InterfaceRequests["hello"]["from"], "launcher" | "extension" | "builder">;
type Reply<M extends RequestName> = InterfaceRequests[M]["reply"];

/** What a handler throws to answer with a problem. */
export class Refusal extends Error {
  readonly problem: Problem;

  constructor(problem: Problem) {
    super(problem.code);
    this.problem = problem;
  }
}

/** Which window sends what. The real launcher refuses everything else. */
const senders: { [window in Window]: readonly (RequestName | NoticeName)[] } = {
  "main-window": [
    "hello",
    "cancel",
    "operation.start-item",
    "operation.start",
    "operation.confirm",
    "operation.undo",
    "operation.shown",
    "operation.hold",
    "operation.drop",
    "search.query",
    "settings.read",
    "view.used",
    "view.leave",
    "view.lost",
    "view.open-link",
    "view.toast-closed",
    "window.hide",
    "window.ask-permission",
  ],
  "settings-window": [
    "hello",
    "cancel",
    "settings.read",
    "settings.change",
    "window.ask-permission",
  ],
  "approval-window": ["hello", "cancel", "approval.answer", "approval.shown", "approval.hold"],
  "strip-window": ["hello", "cancel", "operation.undo", "strip.gone"],
  "overlay-window": ["hello", "cancel"],
};

export interface Logged {
  method: string;
  params: unknown;
}

/** Stands in for the launcher where there is none: in a browser and in tests.
 * It speaks the real messages, refuses what the launcher refuses, and only
 * makes up what they say. */
export class FakeCore implements Link {
  readonly window: Window;
  /** Everything the window has sent, for the tests. */
  readonly log: Logged[] = [];
  /** Set to let the start fail, as if there were no launcher. */
  isUnreachable = false;
  readonly #requests = new Map<
    string,
    (params: never, signal: AbortSignal) => unknown | Promise<unknown>
  >();
  readonly #notices = new Map<string, (params: never) => void>();
  readonly #open = new Map<number, AbortController>();
  readonly #answers = new Map<number, (result: unknown) => void>();
  #receive: ((message: string) => void) | undefined;
  #greeted = false;
  #next = 1;
  readonly #ready: (() => void)[] = [];
  readonly #said = new Map<NoticeName, unknown>();

  constructor(window: Window) {
    this.window = window;
  }

  on<M extends RequestName>(
    method: M,
    answer: (
      params: InterfaceRequests[M]["params"],
      signal: AbortSignal,
    ) => Reply<M> | Promise<Reply<M>>,
  ): void {
    this.#requests.set(method, answer as (params: never, signal: AbortSignal) => unknown);
  }

  hear<M extends NoticeName>(
    method: M,
    listener: (params: InterfaceNotices[M]["params"]) => void,
  ): void {
    this.#notices.set(method, listener as (params: never) => void);
  }

  /** Runs once the window has said hello. */
  whenReady(run: () => void): void {
    this.#ready.push(run);
  }

  notify<M extends NoticeName>(method: M, params: InterfaceNotices[M]["params"]): void {
    this.#said.set(method, params);
    this.#deliver({ jsonrpc: "2.0", method, params });
  }

  /** The last thing of this kind that the window was told. */
  last<M extends NoticeName>(method: M): InterfaceNotices[M]["params"] {
    return this.#said.get(method) as InterfaceNotices[M]["params"];
  }

  /** Asks the window something, as the launcher does. */
  ask<M extends RequestName>(method: M, params: InterfaceRequests[M]["params"]): Promise<Reply<M>> {
    const id = this.#next++;
    return new Promise((resolve) => {
      this.#answers.set(id, resolve as (result: unknown) => void);
      this.#deliver({ jsonrpc: "2.0", id, method, params });
    });
  }

  async open(receive: (message: string) => void): Promise<void> {
    if (this.isUnreachable) throw new Error("no launcher");
    this.#receive = receive;
  }

  async send(message: string): Promise<void> {
    if (new TextEncoder().encode(message).length > INTERFACE_LIMIT) {
      throw new Error("The window sent more than the channel carries");
    }
    const frame = JSON.parse(message) as {
      id?: number;
      method?: string;
      params?: unknown;
      result?: unknown;
    };
    // The answer comes later, as it does over the real channel.
    setTimeout(() => void this.#handle(frame), 0);
  }

  picture(source: PictureSource): string {
    return picture(source);
  }

  async #handle(frame: {
    id?: number;
    method?: string;
    params?: unknown;
    result?: unknown;
  }): Promise<void> {
    const { id, method, params } = frame;
    if (method === undefined) {
      if (id !== undefined) this.#answers.get(id)?.(frame.result);
      return;
    }
    this.log.push({ method, params });
    if (!(senders[this.window] as readonly string[]).includes(method)) {
      this.#fail(id, { code: "bad-message", message: `${this.window} may not send ${method}` });
      return;
    }
    if (method === "hello") {
      this.#greeted = true;
      this.#deliver({ jsonrpc: "2.0", id, result: { protocol: PROTOCOL } });
      for (const run of this.#ready) run();
      return;
    }
    if (!this.#greeted) {
      this.#fail(id, { code: "bad-message", message: "hello comes first" });
      return;
    }
    if (id === undefined) {
      if (method === "cancel") this.#open.get((params as { id: number }).id)?.abort();
      else this.#notices.get(method)?.(params as never);
      return;
    }
    const stop = new AbortController();
    this.#open.set(id, stop);
    const stopped = new Promise<never>((_, reject) => {
      stop.signal.addEventListener("abort", () => reject(new Refusal({ code: "cancelled" })));
    });
    stopped.catch(() => {});
    try {
      const answer = this.#requests.get(method);
      if (!answer) throw new Refusal({ code: "unsupported", message: "The sample cannot do this" });
      const result = await Promise.race([answer(params as never, stop.signal), stopped]);
      this.#deliver({ jsonrpc: "2.0", id, result });
    } catch (error) {
      const problem: Problem =
        error instanceof Refusal
          ? error.problem
          : { code: "failed", message: String(error), may_have_happened: false };
      this.#fail(id, problem);
    }
    this.#open.delete(id);
  }

  #fail(id: number | undefined, problem: Problem): void {
    if (id === undefined) return;
    this.#deliver({
      jsonrpc: "2.0",
      id,
      error: { code: -32000, message: problem.code, data: problem },
    });
  }

  #deliver(frame: object): void {
    this.#receive?.(JSON.stringify(frame));
  }
}

/** The clock of the launcher for one press or hold. */
export class Guard {
  #shownAt: number | undefined;
  #heldSince: number | undefined;
  readonly #hold: number | undefined;
  readonly #deaf: number;
  readonly expiresAt: number;

  constructor(hold: number | undefined, deaf: number, lifetime = APPROVAL_LIFETIME_MS) {
    this.#hold = hold;
    this.#deaf = deaf;
    this.expiresAt = Date.now() + lifetime;
  }

  shown(): void {
    this.#shownAt = performance.now();
    this.#heldSince = undefined;
  }

  held(isHeld: boolean): void {
    this.#heldSince = isHeld ? performance.now() : undefined;
  }

  /** Throws unless the press counts. */
  check(needsHold = this.#hold !== undefined): void {
    const now = performance.now();
    if (this.#shownAt === undefined || now - this.#shownAt < this.#deaf) {
      throw new Refusal({ code: "not-approved", reason: "too-early" });
    }
    if (needsHold) {
      const since = this.#heldSince;
      this.#heldSince = undefined;
      if (since === undefined || now - since < (this.#hold ?? 0)) {
        throw new Refusal({ code: "not-approved", reason: "held-too-short" });
      }
    }
  }
}

export const cardGuard = (destroys: boolean) =>
  new Guard(destroys ? HOLD_MS : undefined, CARD_DEAF_MS);

/** A drawing instead of a picture, because there is no launcher to read one. */
function picture(source: PictureSource): string {
  if (source.from === "web" && source.url.includes("missing")) return "data:image/png,none";
  const words = JSON.stringify(source);
  let sum = 7;
  for (const letter of words) sum = (sum * 31 + letter.charCodeAt(0)) % 360;
  const color = `hsl(${sum} 45% 45%)`;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" fill="${color}"/><circle cx="32" cy="26" r="12" fill="#fff"/><path d="M10 64a22 22 0 0 1 44 0" fill="#fff"/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}
