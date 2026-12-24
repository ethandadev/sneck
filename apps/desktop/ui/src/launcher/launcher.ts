import type {
  HandlerId,
  Prepared,
  Problem,
  Row,
  Sent,
  Started,
  UndoOffer,
  ViewId,
} from "@sneck/contracts";
import { settleLeaving } from "../core/leaving";
import type { Link } from "../core/link";
import { Peer, problemOf } from "../core/peer";
import { followLauncher } from "../core/system";
import type { NoteContent } from "../kit/Note";
import { UNDONE } from "../kit/Strip";
import { type Host, type NumberedToast, ViewModel } from "../view/model";
import { SearchModel } from "./search";

/** A call that waits for a second press or a complete hold. */
export interface Asking {
  prepared: Prepared;
  isBusy: boolean;
  /** Something about the last try, such as a hold that was too short. */
  problem?: Problem | undefined;
}

/** Everything the main window shows. */
export class Launcher {
  state: "starting" | "ready" | "unreachable" = "starting";
  problem: Problem | undefined;
  asking: Asking | undefined;
  note: NoteContent | undefined;
  isUndoing = false;
  /** The row that was started and has not answered yet. */
  starting: string | undefined;
  /** Something that is leaving the computer right now. */
  crossing: { id: number; sent: Sent } | undefined;
  /** Goes up when the field should have the keyboard again. */
  shown = 0;
  readonly search: SearchModel;
  readonly pictures: Link["picture"];
  readonly #peer: Peer;
  readonly #views = new Map<ViewId, ViewModel>();
  /** The row that opened a view. */
  readonly #openedBy = new Map<ViewId, Row>();
  /** Messages of commands whose view has closed. Their buttons go on working. */
  readonly #toasts = new Map<ViewId, NumberedToast>();
  /** The last message of each command that the person closed. */
  readonly #closedToasts = new Map<ViewId, number>();
  /** The open views, the last one on top. */
  #open: ViewId[] = [];
  readonly #watchers = new Set<() => void>();
  #version = 0;
  #generation = 0;
  #notes = 0;

  constructor(link: Link) {
    this.pictures = (source) => link.picture(source);
    this.#peer = new Peer(link);
    this.search = new SearchModel({
      nextGeneration: () => (this.#generation += 1),
      // Before the launcher has answered `hello` nothing else may be sent, and
      // `start` asks again for whatever was typed by then.
      ask: (query, signal) =>
        this.state === "ready"
          ? this.#peer.request("search.query", query, signal)
          : new Promise(() => {}),
      now: () => performance.now(),
    });
    this.#listen();
  }

  readonly subscribe = (watcher: () => void): (() => void) => {
    this.#watchers.add(watcher);
    return () => this.#watchers.delete(watcher);
  };
  readonly version = (): number => this.#version;

  get view(): ViewModel | undefined {
    const top = this.#open.at(-1);
    return top === undefined ? undefined : this.#views.get(top);
  }

  /** The latest message of a command whose view has closed. */
  get looseToast(): [ViewId, NumberedToast] | undefined {
    return [...this.#toasts].at(-1);
  }

  pressToast(view: ViewId, handler: HandlerId): void {
    const event = { view, handler, generation: this.#generation, value: { kind: "none" as const } };
    void this.#finish(this.#peer.request("view.used", { event }), undefined);
  }

  /** The person closes the message of a command, whether its view is open or
   * not. Nothing that comes with its number later shows it again. */
  closeToast(view: ViewId): void {
    const open = this.#views.get(view);
    const toast = open ? open.toast : this.#toasts.get(view);
    if (!toast) return;
    const { number } = toast;
    this.#closedToasts.set(view, number);
    this.#peer.notify("view.toast-closed", { view, number });
    this.#putToast(view, undefined);
  }

  async start(): Promise<void> {
    this.state = "starting";
    this.problem = undefined;
    this.#changed();
    try {
      await this.#peer.start();
      this.state = "ready";
      this.search.type(this.search.text);
    } catch (error) {
      this.state = "unreachable";
      this.problem = problemOf(error);
    }
    this.#changed();
  }

  // What the person does in the search.

  /** Runs a row exactly as it was shown. */
  async run(row: Row): Promise<void> {
    if (this.starting !== undefined) return;
    this.starting = row.key;
    this.#tidyNote();
    this.#changed();
    const { generation, revision } = this.search;
    const request = this.#peer.request("operation.start-item", {
      key: row.key,
      generation,
      revision,
    });
    request.then(
      (started) => started.kind === "opened" && this.#openedBy.set(started.view, row),
      () => {},
    );
    await this.#finish(request, () => void this.run(row));
    this.starting = undefined;
    this.#changed();
  }

  hide(): void {
    this.#peer.notify("window.hide", {});
  }

  // A call that waits.

  shownPrepared(): void {
    if (this.asking) this.#peer.notify("operation.shown", { id: this.asking.prepared.id });
  }

  holdPrepared(held: boolean): void {
    if (this.asking) this.#peer.notify("operation.hold", { id: this.asking.prepared.id, held });
  }

  async confirm(): Promise<void> {
    const { asking } = this;
    if (!asking || asking.isBusy) return;
    this.#ask({ prepared: asking.prepared, isBusy: true });
    try {
      const started = await this.#peer.request("operation.confirm", { id: asking.prepared.id });
      this.#ask(undefined);
      this.#take(started);
    } catch (error) {
      const problem = problemOf(error);
      const goesOn = problem.code === "not-approved" && problem.reason !== "expired";
      if (goesOn) this.#ask({ prepared: asking.prepared, isBusy: false, problem });
      else {
        this.#ask(undefined);
        this.#say({ problem });
      }
    }
  }

  dropPrepared(): void {
    if (!this.asking || this.asking.isBusy) return;
    this.#peer.notify("operation.drop", { id: this.asking.prepared.id });
    this.#ask(undefined);
  }

  // Undo and messages.

  /** False if there is nothing to take back. */
  undo(offer: UndoOffer | undefined = this.note?.undo): boolean {
    if (!offer || this.isUndoing) return false;
    this.isUndoing = true;
    this.#changed();
    const request = this.#peer
      .request("operation.undo", { id: offer.id })
      .then((started) =>
        started.kind === "done" && started.message == null
          ? { ...started, message: UNDONE }
          : started,
      );
    void this.#finish(request, () => this.undo(offer)).then(() => {
      this.isUndoing = false;
      this.#changed();
    });
    return true;
  }

  /** Takes an old message away when something new starts. A way back stays for
   * as long as it was promised. */
  #tidyNote(): void {
    if (!this.note?.undo) this.note = undefined;
  }

  closeNote(): void {
    this.note = undefined;
    this.#changed();
  }

  askPermission(problem: Extract<Problem, { code: "permission-missing" }>): void {
    const { permission, app } = problem;
    this.#peer.notify("window.ask-permission", { permission, app: app ?? null });
  }

  // Views.

  leaveView(): void {
    settleLeaving();
    const { view } = this;
    if (view) this.#peer.notify("view.leave", { kept: view.kept() });
  }

  /** Leaves the open view and starts what opened it once more. Nothing where
   * the window did not open it. */
  get reopen(): (() => void) | undefined {
    const row = this.view && this.#openedBy.get(this.view.id);
    if (!row) return undefined;
    return () => {
      this.leaveView();
      void this.run(row);
    };
  }

  openLink(url: string): void {
    const { view } = this;
    if (view) this.#peer.notify("view.open-link", { view: view.id, url });
  }

  endCrossing(): void {
    this.crossing = undefined;
    this.#changed();
  }

  readonly #host: Host = {
    nextGeneration: () => (this.#generation += 1),
    generation: () => this.#generation,
    now: () => performance.now(),
    use: (view, handler, value, runs) => {
      const generation = this.#generation;
      if (runs) view.setWorking(handler, true);
      const request = this.#peer.request("view.used", {
        event: { view: view.id, handler, generation, value },
      });
      const again = runs ? () => this.#host.use(view, handler, value, runs) : undefined;
      void this.#finish(request, again).then(() => {
        if (runs) view.setWorking(handler, false);
      });
    },
  };

  async #finish(request: Promise<Started>, retry: (() => void) | undefined): Promise<void> {
    try {
      this.#take(await request);
    } catch (error) {
      const problem = problemOf(error);
      if (problem.code !== "cancelled") this.#say({ problem, retry });
    }
  }

  #take(started: Started): void {
    if (started.kind === "needs-confirm") {
      this.#ask({ prepared: started.prepared, isBusy: false });
      return;
    }
    const { message, undo } = started;
    if (message != null || undo) this.#say({ text: message ?? undefined, undo: undo ?? undefined });
  }

  #ask(asking: Asking | undefined): void {
    this.asking = asking;
    this.#changed();
  }

  #say(content: Omit<NoteContent, "id">): void {
    this.#notes += 1;
    this.note = { id: this.#notes, ...content };
    this.#changed();
  }

  #listen(): void {
    const peer = this.#peer;
    followLauncher(peer);
    peer.on("window.shown", ({ message, search }) => {
      this.shown += 1;
      if (search != null && search !== this.search.text) this.search.type(search);
      if (message != null) this.#say({ text: message });
      this.#changed();
    });
    peer.answer("window.clear", () => {
      const kept = this.view?.kept() ?? null;
      this.#views.clear();
      this.#openedBy.clear();
      this.#toasts.clear();
      this.#closedToasts.clear();
      this.#open = [];
      this.asking = undefined;
      this.note = undefined;
      this.crossing = undefined;
      this.starting = undefined;
      this.search.clear();
      this.#changed();
      return { kept };
    });
    peer.on("search.results", (results) => this.search.receive(results));
    peer.on("search.clear", ({ view, to_top }) => {
      if (view == null) {
        this.search.empty(to_top);
        return;
      }
      const page = this.#views.get(view)?.page;
      if (page?.kind === "list" || page?.kind === "grid") this.#views.get(view)?.type(page, "");
    });
    peer.on("operation.sent", (sent) => {
      this.#notes += 1;
      this.crossing = { id: this.#notes, sent };
      this.#changed();
    });
    peer.on("view.opened", (opened) => {
      this.#views.set(opened.view, new ViewModel(opened, this.#host));
      this.#open = [...this.#open.filter((id) => id !== opened.view), opened.view];
      this.asking = undefined;
      this.#tidyNote();
      this.#changed();
    });
    peer.on("view.changed", (changed) => {
      const view = this.#views.get(changed.update.view);
      if (!view) return;
      if (!view.apply(changed)) {
        peer.notify("view.lost", { view: view.id });
        this.#close(view.id);
        const message = `${view.title} was closed, because a part of it was missing`;
        this.#say({ problem: { code: "failed", message, may_have_happened: true } });
      }
    });
    peer.on("view.closed", ({ view }) => this.#close(view));
    peer.on("view.toast", ({ view, number, toast }) => {
      const shown = this.#views.get(view)?.toast ?? this.#toasts.get(view);
      // A late change of an older message must not take the newer one away.
      if (shown && number < shown.number) return;
      if (number <= (this.#closedToasts.get(view) ?? -1)) return;
      this.#putToast(view, toast ? { ...toast, number } : undefined);
    });
  }

  #putToast(view: ViewId, toast: NumberedToast | undefined): void {
    const open = this.#views.get(view);
    if (open) open.setToast(toast);
    else {
      this.#keepToast(view, toast);
      this.#changed();
    }
  }

  #keepToast(view: ViewId, toast: NumberedToast | undefined): void {
    this.#toasts.delete(view);
    if (toast) this.#toasts.set(view, toast);
  }

  #close(id: ViewId): void {
    this.#keepToast(id, this.#views.get(id)?.toast);
    this.#views.delete(id);
    this.#openedBy.delete(id);
    this.#open = this.#open.filter((one) => one !== id);
    this.shown += 1;
    this.#changed();
  }

  #changed(): void {
    this.#version += 1;
    for (const watcher of [...this.#watchers]) watcher();
  }
}
