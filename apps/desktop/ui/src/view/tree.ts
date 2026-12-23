import type { GridLayout, Node, NodeId } from "@sneck/contracts";
import { filterRanked, fold, queryWords, score } from "../kit/match";

export type Kind = Node["kind"];
export type NodeOf<K extends Kind> = Extract<Node, { kind: K }>;
export type Nodes = ReadonlyMap<NodeId, Node>;

export type FieldNode = NodeOf<
  "checkbox" | "date-field" | "dropdown" | "file-picker" | "tag-picker" | "text-field"
>;
export type Collection = NodeOf<"list" | "grid">;
export type ItemNode = NodeOf<"list-item" | "grid-item">;

const fieldKinds: ReadonlySet<Kind> = new Set<FieldNode["kind"]>([
  "checkbox",
  "date-field",
  "dropdown",
  "file-picker",
  "tag-picker",
  "text-field",
]);

export function isField(node: Node): node is FieldNode {
  return fieldKinds.has(node.kind);
}

export function childrenOf(nodes: Nodes, parent: Node): Node[] {
  return parent.children.flatMap((id) => nodes.get(id) ?? []);
}

/** The first child of a kind. */
export function childOf<K extends Kind>(
  nodes: Nodes,
  parent: Node | undefined,
  kind: K,
): NodeOf<K> | undefined {
  if (!parent) return undefined;
  return childrenOf(nodes, parent).find((node): node is NodeOf<K> => node.kind === kind);
}

/** A row of a list or a group of cells, with the heading it stands under. */
export interface Group {
  title?: string | null;
  subtitle?: string | null;
  layout?: GridLayout | null;
  items: ItemNode[];
}

/** The items of a list or a grid that fit the text, in groups. Best match first
 * if the interface ranks them, and then headings make no sense any more. */
export function groupsOf(nodes: Nodes, root: Collection, text: string): Group[] {
  const groups: Group[] = [];
  let loose: Group | undefined;
  for (const child of childrenOf(nodes, root)) {
    if (child.kind === "section") {
      loose = undefined;
      const items = childrenOf(nodes, child).filter(isItem);
      const { title, subtitle, layout } = child;
      if (items.length > 0) groups.push({ title, subtitle, layout, items } as Group);
    } else if (isItem(child)) {
      if (!loose) groups.push((loose = { items: [] }));
      loose.items.push(child);
    }
  }
  const filter = root.search?.filter ?? "owner";
  if (filter === "owner" || queryWords(text).length === 0) return groups;
  if (filter === "ranked") {
    const items = filterRanked(
      groups.flatMap((group) => group.items),
      text,
      wordsOf,
    );
    return items.length > 0 ? [{ items }] : [];
  }
  const query = queryWords(text);
  return groups
    .map((group) => ({
      ...group,
      items: group.items.filter((item) => score(query, wordsOf(item).map(fold)) > 0),
    }))
    .filter((group) => group.items.length > 0);
}

function isItem(node: Node): node is ItemNode {
  return node.kind === "list-item" || node.kind === "grid-item";
}

function wordsOf(item: ItemNode): string[] {
  return [item.title ?? "", item.subtitle ?? "", ...item.keywords];
}

/** One line of an action panel. */
export type PanelLine =
  | { kind: "heading"; title: string }
  | { kind: "entry"; node: NodeOf<"panel-action" | "panel-menu"> };

/** The lines of a panel or of a menu in it, with a heading for each section. */
export function panelLines(nodes: Nodes, parent: Node | undefined, text = ""): PanelLine[] {
  if (!parent) return [];
  const groups: { title?: string | null; entries: NodeOf<"panel-action" | "panel-menu">[] }[] = [];
  for (const child of childrenOf(nodes, parent)) {
    if (child.kind === "panel-section") {
      groups.push({ title: child.title ?? null, entries: childrenOf(nodes, child).filter(isEntry) });
    } else if (isEntry(child)) {
      groups.push({ entries: [child] });
    }
  }
  const query = queryWords(text);
  return groups.flatMap(({ title, entries }) => {
    const found = entries.filter((node) => query.length === 0 || score(query, [fold(node.title)]));
    if (found.length === 0) return [];
    const lines: PanelLine[] = found.map((node) => ({ kind: "entry", node }));
    return title ? [{ kind: "heading" as const, title }, ...lines] : lines;
  });
}

function isEntry(node: Node): node is NodeOf<"panel-action" | "panel-menu"> {
  return node.kind === "panel-action" || node.kind === "panel-menu";
}

/** All actions of a panel, also those in its menus, for their keys. */
export function allActions(nodes: Nodes, panel: Node | undefined): NodeOf<"panel-action">[] {
  return panelLines(nodes, panel).flatMap((line) => {
    if (line.kind === "heading") return [];
    return line.node.kind === "panel-action" ? [line.node] : allActions(nodes, line.node);
  });
}

/** Every node of one page, from its root down. */
export function* walk(nodes: Nodes, root: NodeId): Generator<Node> {
  const node = nodes.get(root);
  if (!node) return;
  yield node;
  for (const child of node.children) yield* walk(nodes, child);
}
