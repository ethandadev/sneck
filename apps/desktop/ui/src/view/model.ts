import type {
  Alert,
  Effect,
  EventValue,
  Generation,
  HandlerId,
  Kept,
  KeptField,
  LoadState,
  Node,
  NodeId,
  Toast,
  Value,
  ViewChanged,
  ViewId,
  ViewOpened,
  ViewOwner,
  ViewUpdate,
} from "@sneck/contracts";
import { settleLeaving } from "../core/leaving";
import {
  childOf,
  childrenOf,
  type Collection,
  type FieldNode,
  type Group,
  groupsOf,
  isField,
  type ItemNode,
  type Nodes,
  walk,
} from "./tree";

/** Something the person or the owner put somewhere, and after which event the
 * person did so last. */
interface Held<T> {
  value: T;
  changedAt: Generation;
}

interface Selection extends Held<string | undefined> {
  /** Chosen by the window, because the person had chosen nothing. */
  isAutomatic: boolean;
  /** Follows the first item until the owner has answered this event. */
  settlesAt: Generation | undefined;
  /** When it moved without the person. */
  movedAt: number;
}

/** Enter does nothing for this long after a selection moved by itself, so that
 * it cannot hit something that was not there a moment ago. */
export const SETTLE_MS = 300;

/** The short message of an extension. A change of it keeps its number. */
export type NumberedToast = Toast & { number: number };

/** What `ViewModel` needs from its window. */
export interface Host {
  /** One more than every number before it. */
  nextGeneration(): Generation;
  generation(): Generation;
  /** Something that `runs` is shown as working until it has answered, and can
   * be tried again. */
  use(view: ViewModel, handler: HandlerId, value: EventValue, runs: boolean): void;
  now(): number;
}

/** One open view: its tree and what the person did in it. */
export class ViewModel {
  readonly id: ViewId;
  readonly title: string;
  readonly owner: ViewOwner;
  nodes: Nodes = new Map();
  roots: readonly NodeId[] = [];
  state: LoadState = { state: "loading" };
  alert: Alert | undefined;
  toast: NumberedToast | undefined;
  readonly effects = new Map<HandlerId, Effect>();
  /** Handlers that have not answered yet. */
  readonly working = new Set<HandlerId>();
  /** The field that the owner gave the keyboard to, and how often it did. */
  focus: { id: NodeId; count: number } | undefined;

  readonly #host: Host;
  readonly #kept: Kept | undefined;
  readonly #fields = new Map<string, Held<Value>>();
  readonly #problems = new Map<string, { text: string; isShown: boolean }>();
  /** How often the owner started a field over. */
  readonly #resets = new Map<string, number>();
  readonly #texts = new Map<NodeId, Held<string>>();
  readonly #selections = new Map<NodeId, Selection>();
  readonly #groups = new Map<NodeId, { nodes: Nodes; text: string; groups: Group[] }>();
  readonly #watchers = new Set<() => void>();
  #revision = 0;
  /** The last event that the owner has seen. */
  #answered: Generation = 0;
  #version = 0;

  constructor(opened: ViewOpened, host: Host) {
    this.id = opened.view;
    this.title = opened.title;
    this.owner = opened.owner;
    this.#kept = opened.kept ?? undefined;
    this.#host = host;
  }

  readonly subscribe = (watcher: () => void): (() => void) => {
    this.#watchers.add(watcher);
    return () => this.#watchers.delete(watcher);
  };
  readonly version = (): number => this.#version;

  /** The page on top. */
  get page(): Node | undefined {
    const top = this.roots.at(-1);
    return top === undefined ? undefined : this.nodes.get(top);
  }

  get isExtension(): boolean {
    return this.owner.kind === "extension";
  }

  /** False if an update is missing or cannot be drawn. The view has to close
   * then, and it is as it was before. */
  apply({ update, effects }: ViewChanged): boolean {
    if (update.revision !== this.#revision + 1) return false;
    const next = changed(this.nodes, this.roots, update);
    if (!next) return false;
    const { nodes, roots, focused, resets } = next;
    if (focused !== undefined && !nodes.has(focused)) return false;
    for (const id of resets) {
      const node = nodes.get(id);
      if (!node || !isField(node)) return false;
    }
    this.#revision = update.revision;
    this.#answered = Math.max(this.#answered, update.generation);
    this.nodes = nodes;
    this.roots = roots;
    for (const change of update.changes) {
      if (change.change === "state") this.state = change.state;
      if (change.change === "alert") this.alert = change.alert ?? undefined;
    }
    for (const [handler, effect] of Object.entries(effects)) this.effects.set(handler, effect);
    if (focused !== undefined) {
      this.focus = { id: focused, count: (this.focus?.count ?? 0) + 1 };
    }
    this.#follow(update, resets);
    this.#changed();
    return true;
  }

  setToast(toast: NumberedToast | undefined): void {
    this.toast = toast;
    this.#changed();
  }

  setWorking(handler: HandlerId, isWorking: boolean): void {
    if (isWorking) this.working.add(handler);
    else this.working.delete(handler);
    this.#changed();
  }

  // Fields. They go by their name, because the ids of a built-in action follow
  // the position and move when a field appears above.

  field(root: NodeId, node: FieldNode): Value {
    return this.#fields.get(`${root}:${node.name}`)?.value ?? startOf(this.nodes, node, undefined).value;
  }

  setField(root: NodeId, node: FieldNode, value: Value): void {
    const generation = this.#host.nextGeneration();
    this.#fields.set(`${root}:${node.name}`, { value, changedAt: generation });
    if (node.on_change) this.use(node.on_change, { kind: "value", value });
    this.#reportForm(root);
    this.#changed();
  }

  /** Goes up whenever a control has to forget what was typed in it, also if the
   * value of its field stays the same. */
  resetsOf(root: NodeId, node: FieldNode): number {
    return this.#resets.get(`${root}:${node.name}`) ?? 0;
  }

  enterField(root: NodeId, node: FieldNode): void {
    if (node.on_focus) this.use(node.on_focus, { kind: "value", value: this.field(root, node) });
  }

  leaveField(root: NodeId, node: FieldNode): void {
    this.showFieldProblem(root, node);
    if (node.on_leave) this.use(node.on_leave, { kind: "value", value: this.field(root, node) });
  }

  formValues(root: NodeId): Record<string, Value> {
    const values: Record<string, Value> = {};
    for (const node of walk(this.nodes, root)) {
      if (isField(node)) values[node.name] = this.field(root, node);
    }
    return values;
  }

  /** What the window itself finds wrong in a field, such as half a date. Nobody
   * is told while they are still typing it for the first time. */
  fieldProblem(root: NodeId, node: FieldNode): string | undefined {
    const problem = this.#problems.get(`${root}:${node.name}`);
    return problem?.isShown ? problem.text : undefined;
  }

  setFieldProblem(root: NodeId, node: FieldNode, text: string | undefined): void {
    const key = `${root}:${node.name}`;
    const old = this.#problems.get(key);
    if (old?.text === text) return;
    if (text === undefined) this.#problems.delete(key);
    else this.#problems.set(key, { text, isShown: old?.isShown ?? false });
    this.#changed();
  }

  showFieldProblem(root: NodeId, node: FieldNode): void {
    const problem = this.#problems.get(`${root}:${node.name}`);
    if (!problem || problem.isShown) return;
    problem.isShown = true;
    this.#changed();
  }

  /** False if something in the form cannot be sent. The first such field gets
   * the keyboard. */
  checkForm(root: NodeId): boolean {
    settleLeaving();
    const wrong = [...walk(this.nodes, root)].filter(
      (node): node is FieldNode => isField(node) && this.#problems.has(`${root}:${node.name}`),
    );
    const [first] = wrong;
    if (!first) return true;
    for (const node of wrong) this.showFieldProblem(root, node);
    this.focus = { id: first.id, count: (this.focus?.count ?? 0) + 1 };
    this.#changed();
    return false;
  }

  // The search field of a list or a grid.

  text(list: Collection): string {
    return this.#texts.get(list.id)?.value ?? "";
  }

  type(list: Collection, value: string, report = true): void {
    const generation = this.#host.nextGeneration();
    this.#texts.set(list.id, { value, changedAt: generation });
    if (list.search?.filter !== "owner") {
      this.#select(list, this.#first(list), "typing");
    } else if (list.search.on_change) {
      const selection = this.#selections.get(list.id);
      if (selection) Object.assign(selection, { isAutomatic: true, settlesAt: generation });
    }
    if (report) this.reportText(list);
    this.#changed();
  }

  /** Tells the owner what is in the search field. It can wait for a pause. */
  reportText(list: Collection): void {
    const handler = list.search?.on_change;
    if (handler) this.use(handler, { kind: "value", value: this.text(list) });
  }

  // Items and the selected one.

  groups(list: Collection): Group[] {
    const text = this.text(list);
    const known = this.#groups.get(list.id);
    if (known?.nodes === this.nodes && known.text === text) return known.groups;
    const groups = groupsOf(this.nodes, list, text);
    this.#groups.set(list.id, { nodes: this.nodes, text, groups });
    return groups;
  }

  selected(list: Collection): string | undefined {
    return this.#selections.get(list.id)?.value;
  }

  selectedItem(list: Collection): ItemNode | undefined {
    const key = this.selected(list);
    if (key === undefined) return undefined;
    for (const { items } of this.groups(list)) {
      const item = items.find((one) => one.key === key);
      if (item) return item;
    }
    return undefined;
  }

  /** The person selected an item. */
  select(list: Collection, key: string | undefined): void {
    if (this.selected(list) === key) return;
    this.#select(list, key, "person");
    this.#changed();
  }

  /** Whether the owner has seen the last typing. */
  isAnswered(list: Collection): boolean {
    return this.hasAnswered(this.#selections.get(list.id)?.settlesAt ?? 0);
  }

  /** False until the owner has answered the last typing, and for a moment after
   * the selection moved by itself. */
  isSettled(list: Collection): boolean {
    const movedAt = this.#selections.get(list.id)?.movedAt ?? -Infinity;
    return this.isAnswered(list) && this.#host.now() - movedAt >= SETTLE_MS;
  }

  // Events.

  use(handler: HandlerId, value: EventValue): void {
    this.#host.use(this, handler, value, value.kind !== "value");
  }

  /** Runs an action that gets one value, such as a date. */
  run(handler: HandlerId, value: Value): void {
    this.#host.use(this, handler, { kind: "value", value }, true);
  }

  /** Tells the owner a text that it answers with other things to choose from.
   * `hasAnswered` knows when it has. */
  ask(handler: HandlerId, text: string): Generation {
    const generation = this.#host.nextGeneration();
    this.use(handler, { kind: "value", value: text });
    return generation;
  }

  hasAnswered(generation: Generation): boolean {
    return generation <= this.#answered;
  }

  generation(): Generation {
    return this.#host.generation();
  }

  /** What to give back when this view opens again. */
  kept(): Kept {
    const page = this.page;
    const fields: Record<string, KeptField> = {};
    if (page) {
      for (const node of walk(this.nodes, page.id)) {
        if (!isField(node) || (node.kind === "text-field" && node.secret)) continue;
        const value = this.field(page.id, node);
        fields[node.name] = { value, is_date: node.kind === "date-field" };
      }
    }
    const list = page?.kind === "list" || page?.kind === "grid" ? page : undefined;
    return {
      view: this.id,
      search: list?.search ? this.text(list) : null,
      selected: (list && this.selected(list)) ?? null,
      fields,
    };
  }

  #changed(): void {
    this.#version += 1;
    for (const watcher of [...this.#watchers]) watcher();
  }

  #select(list: Collection, key: string | undefined, by: "person" | "typing" | "update"): void {
    const old = this.#selections.get(list.id);
    if (old && old.value === key) return;
    const generation = this.#host.nextGeneration();
    this.#selections.set(list.id, {
      value: key,
      changedAt: by === "update" ? (old?.changedAt ?? 0) : generation,
      isAutomatic: by !== "person",
      settlesAt: by === "update" ? old?.settlesAt : undefined,
      movedAt: by === "update" && old ? this.#host.now() : -Infinity,
    });
    if (list.on_select) this.use(list.on_select, { kind: "value", value: key ?? "" });
  }

  #reportForm(root: NodeId): void {
    const form = this.nodes.get(root);
    if (form?.kind === "form" && form.on_change) {
      this.use(form.on_change, { kind: "form", values: this.formValues(root) });
    }
  }

  #first(list: Collection): string | undefined {
    return this.groups(list)[0]?.items[0]?.key;
  }

  /** Brings what the owner holds back into place after an update, unless the
   * person has changed it since the event that the update answers. A field that
   * starts over follows in any case. */
  #follow(update: ViewUpdate, resets: ReadonlySet<NodeId>): void {
    const isNewer = (held: Held<unknown> | undefined) =>
      held !== undefined && held.changedAt > update.generation;
    for (const root of this.roots) {
      let isOther = false;
      for (const node of walk(this.nodes, root)) {
        if (isField(node)) {
          if (resets.has(node.id)) isOther = this.#resetField(root, node) || isOther;
          else this.#followField(root, node, isNewer);
        }
        if (node.kind === "list" || node.kind === "grid") {
          const text = node.search?.text;
          const held = this.#texts.get(node.id);
          const kept = held === undefined ? this.#kept?.search : undefined;
          if (text != null && !isNewer(held)) {
            this.#texts.set(node.id, { value: text, changedAt: held?.changedAt ?? 0 });
          } else if (kept != null && node.id === this.roots.at(-1)) {
            this.#texts.set(node.id, { value: kept, changedAt: 0 });
          }
          this.#followSelection(node, root, update, isNewer);
        }
      }
      if (isOther) this.#reportForm(root);
    }
    const known = (id: NodeId) => this.nodes.has(id);
    for (const map of [this.#texts, this.#selections, this.#groups]) {
      for (const id of [...map.keys()]) if (!known(id)) map.delete(id);
    }
  }

  /** Puts a field back to its start. True if something else was in it. */
  #resetField(root: NodeId, node: FieldNode): boolean {
    const key = `${root}:${node.name}`;
    const held = this.#fields.get(key);
    const { value, byWindow } = startOf(this.nodes, node, undefined);
    this.#fields.set(key, { value, changedAt: held?.changedAt ?? 0 });
    this.#problems.delete(key);
    this.#resets.set(key, (this.#resets.get(key) ?? 0) + 1);
    const isOther = held ? JSON.stringify(held.value) !== JSON.stringify(value) : byWindow;
    if (isOther && node.on_change) this.use(node.on_change, { kind: "value", value });
    return isOther;
  }

  #followField(
    root: NodeId,
    node: FieldNode,
    isNewer: (held: Held<unknown> | undefined) => boolean,
  ): void {
    const key = `${root}:${node.name}`;
    const held = this.#fields.get(key);
    // The choices of a dropdown can arrive later than the dropdown.
    const hasLost =
      node.kind === "dropdown" && held !== undefined && !fits(this.nodes, node, held.value);
    if (held === undefined || (hasLost && node.value == null)) {
      const start = startOf(this.nodes, node, this.#kept?.fields[node.name]?.value);
      if (held?.value === start.value) return;
      this.#fields.set(key, { value: start.value, changedAt: held?.changedAt ?? 0 });
      if (start.byWindow && node.on_change) {
        this.use(node.on_change, { kind: "value", value: start.value });
      }
    } else if (node.value != null && !isNewer(held)) {
      held.value = node.value;
    }
  }

  #followSelection(
    list: Collection,
    root: NodeId,
    update: ViewUpdate,
    isNewer: (held: Held<unknown> | undefined) => boolean,
  ): void {
    const held = this.#selections.get(list.id);
    if (list.selected != null && !isNewer(held)) {
      const value = list.selected === "" ? undefined : list.selected;
      if (held?.value !== value) {
        this.#selections.set(list.id, {
          value,
          changedAt: held?.changedAt ?? 0,
          isAutomatic: false,
          settlesAt: undefined,
          movedAt: held ? this.#host.now() : -Infinity,
        });
      }
      return;
    }
    const isThere = (key: string | undefined) =>
      key !== undefined &&
      this.groups(list).some(({ items }) => items.some((item) => item.key === key));
    if (!held) {
      const kept = root === this.roots.at(-1) ? (this.#kept?.selected ?? undefined) : undefined;
      // Below the fields of a form the first action belongs to the form.
      const first = list.id === root ? this.#first(list) : undefined;
      if (isThere(kept)) this.#select(list, kept, "update");
      else if (first !== undefined) this.#select(list, first, "update");
      else {
        this.#selections.set(list.id, {
          value: undefined,
          changedAt: 0,
          isAutomatic: true,
          settlesAt: undefined,
          movedAt: -Infinity,
        });
      }
      return;
    }
    if (held.settlesAt !== undefined && update.generation >= held.settlesAt) {
      this.#select(list, this.#first(list), "update");
      const now = this.#selections.get(list.id);
      if (now && this.state.state !== "loading") now.settlesAt = undefined;
    } else if (!isThere(held.value)) {
      // An item that the person chose and that is gone leaves nothing selected,
      // so Enter cannot hit its neighbor.
      const next = held.isAutomatic && list.id === root ? this.#first(list) : undefined;
      if (next !== held.value) this.#select(list, next, "update");
    }
  }
}

/** The value a field starts with, and whether the window picked it. */
function startOf(
  nodes: Nodes,
  node: FieldNode,
  kept: Value | undefined,
): { value: Value; byWindow: boolean } {
  if (node.value != null) return { value: node.value, byWindow: false };
  if (kept !== undefined && fits(nodes, node, kept)) return { value: kept, byWindow: true };
  if (node.default != null && fits(nodes, node, node.default)) {
    return { value: node.default, byWindow: false };
  }
  switch (node.kind) {
    case "checkbox":
      return { value: false, byWindow: false };
    case "tag-picker":
    case "file-picker":
      return { value: [], byWindow: false };
    case "dropdown": {
      const first = optionsOf(nodes, node)[0]?.value;
      return { value: first ?? "", byWindow: first !== undefined };
    }
    case "date-field":
    case "text-field":
      return { value: "", byWindow: false };
  }
}

/** A dropdown can only hold what it offers. */
function fits(nodes: Nodes, node: FieldNode, value: Value): boolean {
  if (node.kind !== "dropdown") return true;
  return optionsOf(nodes, node).some((option) => option.value === value);
}

export interface OptionNode {
  value: string;
  title: string;
  node: Extract<Node, { kind: "dropdown-item" }>;
  heading?: string | undefined;
}

/** The choices of a dropdown or a tag picker. */
export function optionsOf(nodes: Nodes, parent: Node): OptionNode[] {
  return childrenOf(nodes, parent).flatMap((child) => {
    if (child.kind === "dropdown-item") {
      return [{ value: child.value, title: child.title, node: child }];
    }
    if (child.kind !== "section") return [];
    return optionsOf(nodes, child).map((option, index) => ({
      ...option,
      heading: index === 0 ? (child.title ?? undefined) : undefined,
    }));
  });
}

/** The lists and grids of the page on top. In a form they stand between the
 * fields. */
function collectionsOf(model: ViewModel): Collection[] {
  const { page, nodes } = model;
  if (!page) return [];
  const parts = page.kind === "form" ? childrenOf(nodes, page) : [page];
  return parts.filter((part) => part.kind === "list" || part.kind === "grid");
}

/** Whether what Enter and the keys would run now is still what it was a moment
 * ago, when the person decided to press them. */
export function isSettled(model: ViewModel): boolean {
  return collectionsOf(model).every((list) => model.isSettled(list));
}

/** The panel that Enter and the keys use: that of the selected item, or of the
 * page where the item has none. */
export function panelOf(model: ViewModel): Extract<Node, { kind: "action-panel" }> | undefined {
  const page = model.page;
  if (!page) return undefined;
  const { nodes } = model;
  for (const list of collectionsOf(model)) {
    const item = model.selectedItem(list);
    const panel = childOf(nodes, item, "action-panel");
    if (panel) return panel;
    if (list === page && model.groups(list).length === 0) {
      const empty = childOf(nodes, childOf(nodes, list, "empty"), "action-panel");
      if (empty) return empty;
    }
  }
  return childOf(nodes, page, "action-panel");
}

interface Next {
  nodes: Nodes;
  roots: readonly NodeId[];
  focused: NodeId | undefined;
  resets: ReadonlySet<NodeId>;
}

/** Applies the changes to a copy and drops what no page leads to any more.
 * Nothing if a node is named that was never sent or that stands in two places. */
function changed(
  oldNodes: Nodes,
  oldRoots: readonly NodeId[],
  { changes }: ViewUpdate,
): Next | undefined {
  let nodes: Map<NodeId, Node> | undefined;
  let roots = oldRoots;
  let focused: NodeId | undefined;
  const resets = new Set<NodeId>();
  for (const change of changes) {
    if (change.change === "put") {
      nodes ??= new Map(oldNodes);
      nodes.set(change.node.id, change.node);
    } else if (change.change === "children") {
      nodes ??= new Map(oldNodes);
      const node = nodes.get(change.id);
      if (!node) return undefined;
      nodes.set(change.id, { ...node, children: change.children });
    } else if (change.change === "roots") {
      nodes ??= new Map(oldNodes);
      roots = change.ids;
    } else if (change.change === "focus") {
      focused = change.id;
    } else if (change.change === "reset") {
      resets.add(change.id);
    }
  }
  if (!nodes) return { nodes: oldNodes, roots, focused, resets };
  const reached = new Set<NodeId>();
  const open = [...roots];
  for (let id = open.pop(); id !== undefined; id = open.pop()) {
    const node = nodes.get(id);
    if (!node || reached.has(id)) return undefined;
    reached.add(id);
    open.push(...node.children);
  }
  for (const id of nodes.keys()) if (!reached.has(id)) nodes.delete(id);
  return { nodes, roots, focused, resets };
}
