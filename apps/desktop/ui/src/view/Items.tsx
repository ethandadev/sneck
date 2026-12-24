import type { LoadState } from "@sneck/contracts";
import { type Ref, useImperativeHandle, useMemo, useRef, useState } from "react";
import { useSurroundings } from "../core/system";
import { explain } from "../core/problem";
import { useIsCovered } from "../keys/desk";
import type { Intent } from "../keys/rules";
import { ToneSign } from "../kit/Message";
import { RowContent } from "../kit/RowContent";
import { Rows, type RowsHandle } from "../kit/Rows";
import { Accessories, accessoryWords, columnsOf } from "./Accessories";
import { panelOfItem, primaryOf } from "./actions";
import type { ViewModel } from "./model";
import { PictureView } from "./Pictures";
import { useView } from "./tools";
import type { Collection, Group, ItemNode, NodeOf } from "./tree";

/** What the keys of a page do to its items. False if there is nothing to do. */
export interface ItemsHandle {
  move(intent: Intent, isHeld: boolean): boolean;
}

type Line =
  | { kind: "heading"; id: number; title: string; subtitle?: string | null | undefined }
  | { kind: "item"; item: ItemNode; position: number }
  | { kind: "status" };

/** The rows of a list. */
export function ListItems({
  node,
  narrow = false,
  focusable = false,
  onRun,
  ref,
}: {
  node: NodeOf<"list">;
  /** Stands beside a detail or in a form, so its bar does not reach the line. */
  narrow?: boolean;
  /** Has the keyboard, because there is no search field. */
  focusable?: boolean;
  /** A press on the selected row. */
  onRun: () => void;
  ref?: Ref<ItemsHandle>;
}) {
  const { model } = useView();
  const surroundings = useSurroundings();
  const list = useRef<RowsHandle>(null);
  const [moved, setMoved] = useState(0);
  const [eases, setEases] = useState(false);
  const groups = model.groups(node);
  const status = model.page === node ? statusOf(model.state) : undefined;
  const { lines, items } = useMemo(() => linesOf(groups, status !== undefined), [groups, status]);
  const selected = model.selected(node);
  // A list without pictures keeps no room for them.
  const noPicture = useMemo(
    () => (items.some((item) => item.picture) ? null : undefined),
    [items],
  );
  const columns = useMemo(
    () => columnsOf(items.map((item) => ("accessories" in item ? item.accessories : []))),
    [items],
  );
  const isCovered = useIsCovered();
  const isQuiet = narrow || isCovered;
  const at = lines.findIndex((line) => line.kind === "item" && line.item.key === selected);
  const onMore = useMore(model, node, items.length);

  const pick = (item: ItemNode | undefined, isEased: boolean) => {
    if (!item) return false;
    setEases(isEased);
    model.select(node, item.key);
    setMoved((count) => count + 1);
    return true;
  };
  useImperativeHandle(ref, () => ({
    move(intent, isHeld) {
      const target = step(intent, items, selected, list.current?.page() ?? 1);
      return target !== undefined && pick(items[target], !isHeld);
    },
  }));

  return (
    <Rows
      ref={list}
      id={`items-${node.id}`}
      label={node.title ?? model.title}
      count={lines.length}
      total={items.length}
      position={(index) => {
        const line = lines[index];
        return line?.kind === "item" ? line.position + 1 : 0;
      }}
      selected={at === -1 ? undefined : at}
      reach={reachOf(model, items, selected)}
      quiet={isQuiet}
      eases={eases}
      restart={model.text(node)}
      moved={moved}
      busy={model.state.state === "loading"}
      focusable={focusable}
      onEnd={onMore}
      onPoint={(index) => {
        const line = lines[index];
        if (line?.kind !== "item" || line.item.key === selected) return;
        setEases(false);
        model.select(node, line.item.key);
      }}
      onPress={(index) => {
        const line = lines[index];
        if (line?.kind !== "item") return;
        model.select(node, line.item.key);
        onRun();
      }}
      row={(index) => {
        const line = lines[index] as Line;
        if (line.kind === "heading") {
          return {
            key: `heading-${line.id}`,
            id: `heading-${node.id}-${line.id}`,
            heading: true,
            content: (
              <>
                <span className="row-heading-title">{line.title}</span>
                {line.subtitle && <span className="row-subtitle">{line.subtitle}</span>}
              </>
            ),
          };
        }
        if (line.kind === "status") {
          return {
            key: "status",
            id: `status-${node.id}`,
            heading: true,
            content: status && (
              <>
                <ToneSign tone={status.tone} />
                <span className="row-subtitle">{status.words(surroundings)}</span>
              </>
            ),
          };
        }
        const { item } = line as { item: NodeOf<"list-item"> };
        const isSelected = item.key === selected;
        const primary = primaryOf(model, panelOfItem(model, item));
        return {
          key: `item-${item.key}`,
          id: `item-${node.id}-${item.key}`,
          heading: false,
          about: [item.hint, item.picture_hint, item.title_hint, item.subtitle_hint]
            .filter(Boolean)
            .join(". "),
          words: [item.title, item.subtitle, ...accessoryWords(item.accessories)]
            .filter(Boolean)
            .join(". "),
          content: (
            <RowContent
              picture={item.picture ? <PictureView picture={item.picture} /> : noPicture}
              title={item.title}
              hints={{
                row: item.hint,
                picture: item.picture_hint,
                title: item.title_hint,
                subtitle: item.subtitle_hint,
              }}
              subtitle={item.subtitle}
              end={<Accessories of={item.accessories} columns={columns} />}
              enter={narrow ? undefined : primary?.title}
              reach={narrow ? "computer" : (primary?.reach ?? "none")}
              // The dashed line says it once for all of them.
              sign={!narrow && !model.isExtension}
              selected={isSelected && !isQuiet}
              working={isSelected && primary?.isWorking === true}
            />
          ),
        };
      }}
    />
  );
}

function reachOf(model: ViewModel, items: readonly ItemNode[], selected: string | undefined) {
  const item = items.find(({ key }) => key === selected);
  return (item && primaryOf(model, panelOfItem(model, item))?.reach) ?? "none";
}

/** Where a key leads in a row of items that stand below each other. */
export function step(
  intent: Intent,
  items: readonly ItemNode[],
  selected: string | undefined,
  page: number,
): number | undefined {
  const now = items.findIndex((item) => item.key === selected);
  const last = items.length - 1;
  if (last === -1) return undefined;
  const limit = (place: number) => Math.min(last, Math.max(0, place));
  switch (intent) {
    case "next":
      return now === -1 ? 0 : limit(now + 1);
    case "previous":
      return now === -1 ? last : limit(now - 1);
    case "next-page":
      return limit(Math.max(0, now) + page);
    case "previous-page":
      return limit(now - page);
    case "first":
      return 0;
    case "last":
      return last;
    default:
      return undefined;
  }
}

function linesOf(groups: readonly Group[], hasStatus: boolean) {
  const lines: Line[] = [];
  const items: ItemNode[] = [];
  groups.forEach((group, id) => {
    if (group.title) {
      lines.push({ kind: "heading", id, title: group.title, subtitle: group.subtitle });
    }
    for (const item of group.items) {
      lines.push({ kind: "item", item, position: items.length });
      items.push(item);
    }
  });
  if (hasStatus && items.length > 0) lines.push({ kind: "status" });
  return { lines, items };
}

interface Status {
  tone: "working" | "warning" | "danger";
  words(surroundings: Parameters<typeof explain>[1]): string;
}

const loadingStatus: Status = { tone: "working", words: () => "Still loading" };

/** The last row says what is missing. */
export function statusOf(state: LoadState): Status | undefined {
  switch (state.state) {
    case "ready":
      return undefined;
    case "loading":
      return loadingStatus;
    case "partial":
      return { tone: state.still_working ? "working" : "warning", words: () => state.why };
    case "failed":
      return {
        tone: "danger",
        words: (surroundings) => explain(state.problem, surroundings).title,
      };
  }
}

/** Asks for more items once each time the end comes near. */
export function useMore(
  model: ViewModel,
  node: Collection,
  count: number,
): (() => void) | undefined {
  const asked = useRef(-1);
  const handler = node.on_more;
  if (!handler || model.state.state === "loading") return undefined;
  return () => {
    if (count === 0 || asked.current === count || model.working.has(handler)) return;
    asked.current = count;
    model.use(handler, { kind: "none" });
  };
}
