import type { HandlerId, Problem, ShowStrip } from "@sneck/contracts";
import type { Link } from "../core/link";
import { Peer, problemOf } from "../core/peer";
import { followLauncher } from "../core/system";
import { UNDONE } from "../kit/Strip";

interface Shown extends ShowStrip {
  /** Another one for each message, also if the words are the same. */
  id: number;
  isUndoing?: boolean;
  /** Why the undo did not work. */
  problem?: Problem | undefined;
}

/** What the strip says, one message at a time. */
export class Strip {
  shown: Shown | undefined;
  readonly #peer: Peer;
  readonly #watchers = new Set<() => void>();
  #count = 0;

  constructor(link: Link) {
    this.#peer = new Peer(link);
    followLauncher(this.#peer);
    this.#peer.on("strip.show", (message) => {
      this.#tellGone();
      this.#say(message);
    });
  }

  readonly subscribe = (watcher: () => void): (() => void) => {
    this.#watchers.add(watcher);
    return () => this.#watchers.delete(watcher);
  };
  readonly current = (): Shown | undefined => this.shown;

  start(): void {
    // Nobody looks at this window before there is a message, so there is
    // nothing to show if it cannot reach the launcher.
    this.#peer.start().catch((problem: unknown) => {
      console.error("No messages", problemOf(problem));
    });
  }

  /** Takes the strip away, because its time is over or a button was pressed. */
  end(pressed?: HandlerId): void {
    this.#tellGone(pressed);
    this.#show(undefined);
  }

  async undo(): Promise<void> {
    const { id, undo, isUndoing } = this.shown ?? {};
    if (!undo || isUndoing) return;
    this.#show({ ...(this.shown as Shown), isUndoing: true, problem: undefined });
    try {
      const started = await this.#peer.request("operation.undo", { id: undo.id });
      if (this.shown?.id !== id) return;
      // This window cannot ask, so nothing was taken back.
      const asks = started.kind === "needs-confirm";
      this.#say({ message: asks ? "This cannot be undone from here" : (started.message ?? UNDONE) });
    } catch (error) {
      // A newer message stays, however the undo of this one goes.
      if (this.shown?.id !== id) return;
      this.#show({ ...this.shown, isUndoing: false, problem: problemOf(error) } as Shown);
    }
  }

  #say(message: ShowStrip): void {
    this.#count += 1;
    this.#show({ ...message, id: this.#count });
  }

  /** The command waits until it hears once what became of its message. */
  #tellGone(pressed?: HandlerId): void {
    const offer = this.shown?.offer;
    if (!offer) return;
    const { view, number } = offer;
    this.#peer.notify("strip.gone", { view, number, pressed: pressed ?? null });
  }

  #show(next: Shown | undefined): void {
    this.shown = next;
    for (const watcher of this.#watchers) watcher();
  }
}
