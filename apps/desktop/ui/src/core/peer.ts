import {
  INTERFACE_LIMIT,
  type InterfaceNotices,
  type InterfaceRequests,
  MOST_OPEN_REQUESTS,
  PROTOCOL,
  type Problem,
} from "@sneck/contracts";
import type { Link } from "./link";

type RequestName = keyof InterfaceRequests;
type NoticeName = keyof InterfaceNotices;
type Answer<M extends RequestName> = (
  params: InterfaceRequests[M]["params"],
) => InterfaceRequests[M]["reply"];
type Listener<M extends NoticeName> = (params: InterfaceNotices[M]["params"]) => void;

/** A problem that the launcher answered with, or that kept it from answering. */
export class Refused extends Error {
  readonly problem: Problem;

  constructor(problem: Problem) {
    super(problem.code);
    this.problem = problem;
  }
}

/** What went wrong, whatever was thrown. */
export function problemOf(error: unknown): Problem {
  if (error instanceof Refused) return error.problem;
  return { code: "failed", message: "Sneck did not answer", may_have_happened: true };
}

interface Waiting {
  resolve(result: unknown): void;
  reject(error: Refused): void;
}

/** One end of the channel between a window and the launcher. */
export class Peer {
  readonly #link: Link;
  readonly #waiting = new Map<number, Waiting>();
  readonly #listeners = new Map<string, Set<(params: never) => void>>();
  readonly #answers = new Map<string, (params: never) => unknown>();
  #next = 1;

  constructor(link: Link) {
    this.#link = link;
  }

  /** Opens the channel and compares the versions. Nothing else may be sent
   * before this is done. */
  async start(): Promise<void> {
    try {
      await this.#link.open((message) => this.#receive(message));
    } catch {
      throw unreachable();
    }
    const { protocol } = await this.request("hello", { protocol: PROTOCOL });
    if (protocol !== PROTOCOL) {
      throw new Refused({ code: "wrong-version", ours: PROTOCOL, theirs: protocol });
    }
  }

  request<M extends RequestName>(
    method: M,
    params: InterfaceRequests[M]["params"],
    signal?: AbortSignal,
  ): Promise<InterfaceRequests[M]["reply"]> {
    if (this.#waiting.size >= MOST_OPEN_REQUESTS) {
      return Promise.reject(
        new Refused({
          code: "failed",
          message: "Sneck is busy and has not answered earlier requests",
          may_have_happened: false,
        }),
      );
    }
    const id = this.#next++;
    return new Promise((resolve, reject) => {
      this.#waiting.set(id, { resolve: resolve as (result: unknown) => void, reject });
      this.#send({ jsonrpc: "2.0", id, method, params }).catch((error: Refused) => {
        this.#waiting.delete(id);
        reject(error);
      });
      // The request still gets its reply, so it stays in the list.
      signal?.addEventListener("abort", () => {
        if (this.#waiting.has(id)) this.notify("cancel", { id });
      });
    });
  }

  notify<M extends NoticeName>(method: M, params: InterfaceNotices[M]["params"]): void {
    this.#send({ jsonrpc: "2.0", method, params }).catch((error: Refused) => {
      console.error(`${method} was not sent`, error.problem);
    });
  }

  /** Runs for each notice with this name until the returned function is called. */
  on<M extends NoticeName>(method: M, listener: Listener<M>): () => void {
    const listeners = this.#listeners.get(method) ?? new Set();
    this.#listeners.set(method, listeners);
    listeners.add(listener as (params: never) => void);
    return () => listeners.delete(listener as (params: never) => void);
  }

  /** Answers the requests of the launcher with this name. */
  answer<M extends RequestName>(method: M, answer: Answer<M>): () => void {
    this.#answers.set(method, answer as (params: never) => unknown);
    return () => {
      if (this.#answers.get(method) === answer) this.#answers.delete(method);
    };
  }

  async #send(frame: object): Promise<void> {
    const text = JSON.stringify(frame);
    // A UTF-16 unit takes at most three bytes, so most messages need no count.
    if (
      text.length * 3 > INTERFACE_LIMIT &&
      new TextEncoder().encode(text).length > INTERFACE_LIMIT
    ) {
      throw new Refused({ code: "too-large", limit: INTERFACE_LIMIT });
    }
    try {
      await this.#link.send(text);
    } catch {
      throw unreachable();
    }
  }

  #receive(text: string): void {
    const frame = JSON.parse(text) as Record<string, unknown>;
    const id = frame.id as number | undefined;
    if (typeof frame.method === "string") {
      if (id === undefined) {
        for (const listener of [...(this.#listeners.get(frame.method) ?? [])]) {
          listener(frame.params as never);
        }
      } else {
        this.#reply(id, frame.method, frame.params);
      }
      return;
    }
    if (id === undefined || id === null) return;
    const waiting = this.#waiting.get(id);
    this.#waiting.delete(id);
    if (frame.error) {
      waiting?.reject(new Refused((frame.error as { data: Problem }).data));
    } else {
      waiting?.resolve(frame.result);
    }
  }

  #reply(id: number, method: string, params: unknown): void {
    const answer = this.#answers.get(method);
    if (!answer) {
      const message = `This window does not answer ${method}`;
      const data: Problem = { code: "bad-message", message };
      void this.#send({ jsonrpc: "2.0", id, error: { code: -32600, message, data } });
      return;
    }
    void this.#send({ jsonrpc: "2.0", id, result: answer(params as never) });
  }
}

function unreachable(): Refused {
  return new Refused({
    code: "failed",
    message: "The window cannot reach the rest of Sneck",
    may_have_happened: false,
  });
}
