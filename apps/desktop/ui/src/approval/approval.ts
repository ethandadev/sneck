import {
  type ApprovalCard,
  type ApprovalChoice,
  type ApprovalId,
  CARD_DEAF_MS,
  HOLD_MS,
  type Problem,
} from "@sneck/contracts";
import type { Link } from "../core/link";
import { Peer, problemOf } from "../core/peer";
import { followLauncher } from "../core/system";
import { type Choice, holdTo } from "../kit/Choices";
import { affectedBy } from "./Facts";

/** Everything the approval window shows. */
export class Approval {
  state: "starting" | "ready" | "unreachable" = "starting";
  /** Why the window cannot be used, or why the last answer did not count. */
  problem: Problem | undefined;
  card: ApprovalCard | undefined;
  /** Goes up with every card that is shown, also when it is the same one. */
  shows = 0;
  /** The card is still there to read, but nobody can answer it any more. */
  isOver = false;
  /** Presses do not count yet. */
  isDeaf = true;
  /** The answer that is on its way or that was taken. */
  answering: ApprovalChoice | undefined;
  /** The answer was taken. The launcher closes the window now. */
  isTaken = false;
  readonly #peer: Peer;
  readonly #watchers = new Set<() => void>();
  #version = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;
  /** The launcher has closed the card. */
  #isClosed = false;

  constructor(link: Link) {
    this.#peer = new Peer(link);
    followLauncher(this.#peer);
    this.#peer.on("approval.show", ({ card }) => {
      // The time of the card before must not run out for this one.
      clearTimeout(this.#timer);
      this.card = card;
      this.shows += 1;
      this.#isClosed = false;
      this.isOver = false;
      this.isTaken = false;
      this.isDeaf = true;
      this.answering = undefined;
      this.problem = undefined;
      this.#changed();
    });
    this.#peer.on("approval.close", ({ id }) => {
      if (this.card?.id !== id) return;
      this.#isClosed = true;
      // The answer that is on its way counts or not, and only its reply knows.
      if (!this.answering) this.isOver = true;
      this.#changed();
    });
  }

  readonly subscribe = (watcher: () => void): (() => void) => {
    this.#watchers.add(watcher);
    return () => this.#watchers.delete(watcher);
  };
  readonly version = (): number => this.#version;

  async start(): Promise<void> {
    this.state = "starting";
    this.#changed();
    try {
      await this.#peer.start();
      this.state = "ready";
      this.problem = undefined;
    } catch (error) {
      this.state = "unreachable";
      this.problem = problemOf(error);
    }
    this.#changed();
  }

  /** The whole card is on the screen, for the first time or again. */
  shown(id: ApprovalId): void {
    if (this.card?.id !== id || this.isOver) return;
    this.#peer.notify("approval.shown", { id });
    this.isDeaf = true;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => {
      this.isDeaf = false;
      this.#changed();
    }, CARD_DEAF_MS);
    this.#changed();
  }

  hold(held: boolean): void {
    if (this.card) this.#peer.notify("approval.hold", { id: this.card.id, held });
  }

  async answer(choice: ApprovalChoice): Promise<void> {
    const { card } = this;
    if (!card || this.isOver || this.isDeaf || this.answering) return;
    this.answering = choice;
    this.problem = undefined;
    this.#changed();
    try {
      await this.#peer.request("approval.answer", { id: card.id, choice });
      if (this.card?.id === card.id) this.isTaken = true;
    } catch (error) {
      const problem = problemOf(error);
      const goesOn =
        problem.code === "not-approved" &&
        (problem.reason === "held-too-short" || problem.reason === "too-early");
      if (this.card?.id === card.id) {
        this.answering = undefined;
        this.isOver = !goesOn || this.#isClosed;
        // How to answer better is of no use once the card is closed.
        this.problem = goesOn && this.#isClosed ? undefined : problem;
      }
    }
    this.#changed();
  }

  #changed(): void {
    this.#version += 1;
    for (const watcher of [...this.#watchers]) watcher();
  }
}

/** The rows of the card, in the order the launcher gave them. */
export function choicesOf(
  card: ApprovalCard,
  hasSeenAll: boolean,
): (Choice & { title: string })[] {
  const { call, question, reach } = card;
  const destroys = call.risk === "destroy";
  const { title } = question;
  const what = destroys ? holdTo(title, affectedBy(call, title)) : "Run it";
  const running = {
    reach,
    disabledBecause: hasSeenAll ? undefined : "Read to the end first",
    ...(destroys ? { tone: "danger" as const, holdMs: HOLD_MS } : {}),
  };
  const goesTo = question.result_goes_to;
  const all: Record<ApprovalChoice, Choice & { title: string }> = {
    "run-and-show": { id: "run-and-show", title: `${what}, then show me the result`, ...running },
    "run-and-send": {
      id: "run-and-send",
      title: goesTo
        ? `${what} and send the result to ${goesTo}`
        : `${what} and give the result to ${question.model}`,
      ...running,
      reach: goesTo ? "outside" : reach,
    },
    skip: { id: "skip", title: "Skip this step", reach: "here" },
    stop: { id: "stop", title: "Stop the whole task", key: "Esc", reach: "here" },
  };
  return question.choices.map((choice) => all[choice]);
}
