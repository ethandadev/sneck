import type {
  Effect,
  EventValue,
  HandlerId,
  LoadState,
  Node,
  NodeId,
  Started,
  Toast,
  ViewChange,
  ViewEvent,
  ViewId,
  ViewOwner,
} from "@sneck/contracts";
import type { FakeCore } from "./core";

type Kind = Node["kind"];
type PropsOf<K extends Kind> = Omit<Extract<Node, { kind: K }>, "id" | "children" | "kind">;
type Defaults = { [K in Kind]?: Partial<PropsOf<K>> };

/** A node with its children, before it has an id. */
export interface Draft {
  kind: Kind;
  props: object;
  children: Draft[];
}

// What a sample can leave out.
const field = { remembers: false };
const defaults: Defaults = {
  list: { shows_detail: false },
  "list-item": { accessories: [], keywords: [] },
  "grid-item": { keywords: [] },
  detail: { loading: false, loads_pictures: false },
  "text-field": { ...field, lines: false, secret: false, markdown: false },
  checkbox: field,
  dropdown: { ...field, loading: false },
  "dropdown-item": { keywords: [] },
  "date-field": { ...field, with_time: false },
  "tag-picker": field,
  "file-picker": { ...field, files: true, folders: false, several: false, hidden_files: false },
  form: { keeps_draft: false },
  "panel-action": { style: "plain", submits: false, selected: false },
  "panel-menu": { filters: true, loading: false },
  "exact-text": { monospaced: true, marks: [] },
  drawing: { values: {} },
};

export function draft<K extends Kind>(
  kind: K,
  props: Partial<PropsOf<K>> = {},
  children: Draft[] = [],
): Draft {
  return { kind, props: { ...defaults[kind], ...props }, children };
}

export interface SampleView {
  title: string;
  owner: ViewOwner;
  /** The pages, the last one on top. */
  pages: Draft[];
  state?: LoadState;
  effects?: { [handler: HandlerId]: Effect };
  toast?: Toast;
  /** More changes for the first update, such as an alert. */
  also?: ViewChange[];
  on?: (view: OpenSample, handler: HandlerId, value: EventValue) => Started | void;
}

/** A sample view while it is open. It answers every event with an update. */
export class OpenSample {
  readonly id: ViewId;
  readonly #core: FakeCore;
  readonly #sample: SampleView;
  #revision = 0;
  #next: NodeId = 1;
  #seen = 0;
  #changes: ViewChange[] = [];
  #pages: NodeId[] = [];

  constructor(core: FakeCore, id: ViewId, sample: SampleView) {
    this.#core = core;
    this.id = id;
    this.#sample = sample;
  }

  open(): void {
    const { title, owner, pages, state, toast, also } = this.#sample;
    this.#core.notify("view.opened", { view: this.id, title, owner, kept: null });
    if (pages.length > 0) this.show(pages);
    this.#changes.push({ change: "state", state: state ?? { state: "ready" } });
    this.#changes.push(...(also ?? []));
    this.flush();
    if (toast) this.toast(toast);
  }

  used(event: ViewEvent): Started {
    this.#seen = Math.max(this.#seen, event.generation);
    const started = this.#sample.on?.(this, event.handler, event.value);
    this.flush();
    return started ?? { kind: "done" };
  }

  /** Replaces all pages. */
  show(pages: Draft[]): void {
    this.#pages = pages.map((page) => this.#put(page));
    this.#changes.push({ change: "roots", ids: this.#pages });
  }

  change(change: ViewChange): void {
    this.#changes.push(change);
  }

  toast(toast: Toast | null): void {
    this.#core.notify("view.toast", { view: this.id, toast });
  }

  /** Sends what has changed, and an empty update if nothing has. */
  flush(): void {
    this.#revision += 1;
    this.#core.notify("view.changed", {
      update: {
        view: this.id,
        revision: this.#revision,
        generation: this.#seen,
        changes: this.#changes,
      },
      effects: this.#revision === 1 ? (this.#sample.effects ?? {}) : {},
    });
    this.#changes = [];
  }

  #put({ kind, props, children }: Draft): NodeId {
    const id = this.#next++;
    const ids = children.map((child) => this.#put(child));
    this.#changes.push({ change: "put", node: { ...props, kind, id, children: ids } as Node });
    return id;
  }
}
