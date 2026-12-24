import type { GridLayout } from "@sneck/contracts";
import {
  type CSSProperties,
  type Ref,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useSurroundings } from "../core/system";
import { ToneSign } from "../kit/Message";
import { tokenPixels, useSize } from "../kit/measure";
import { ScrollBar } from "../kit/ScrollBar";
import { Accessories, accessoryWords } from "./Accessories";
import { type ItemsHandle, statusOf, useMore } from "./Items";
import { PictureView } from "./Pictures";
import { useView } from "./tools";
import type { Group, NodeOf } from "./tree";

type Cell = NodeOf<"grid-item">;
type Band =
  | { kind: "heading"; top: number; height: number; group: Group }
  | { kind: "cells"; top: number; height: number; cells: Cell[]; layout: GridLayout }
  | { kind: "status"; top: number; height: number };

// Bands drawn above and below the visible part.
const SPARE = 2;

/** Pictures in columns. Only what is near the visible part is drawn. */
export function GridItems({
  node,
  focusable = false,
  onRun,
  ref,
}: {
  node: NodeOf<"grid">;
  /** Has the keyboard, because there is no search field. */
  focusable?: boolean;
  onRun: () => void;
  ref?: Ref<ItemsHandle>;
}) {
  const { model } = useView();
  const surroundings = useSurroundings();
  const box = useRef<HTMLDivElement>(null);
  const { width, height } = useSize(box);
  const [top, setTop] = useState(0);
  const [moved, setMoved] = useState(0);
  const pointer = useRef<{ x: number; y: number }>(undefined);
  const groups = model.groups(node);
  const status = model.page === node ? statusOf(model.state) : undefined;
  const { bands, total } = useMemo(
    () => bandsOf(groups, node.layout, width, status !== undefined),
    [groups, node.layout, width, status],
  );
  const cells = useMemo(() => groups.flatMap((group) => group.items as Cell[]), [groups]);
  const places = useMemo(() => new Map(cells.map((cell, index) => [cell.key, index])), [cells]);
  const selected = model.selected(node);
  const onMore = useMore(model, node, cells.length);

  const scrollTo = (place: number) => {
    if (!box.current) return;
    box.current.scrollTop = place;
    setTop(box.current.scrollTop);
  };
  const text = model.text(node);
  useLayoutEffect(() => scrollTo(0), [text]);
  useLayoutEffect(() => {
    const element = box.current;
    const at = bands.findIndex((band) => has(band, selected));
    const band = bands[at];
    if (moved === 0 || !element || !band) return;
    const above = bands[at - 1];
    const start = above?.kind === "heading" ? above.top : band.top;
    if (start < element.scrollTop) scrollTo(start);
    else if (band.top + band.height > element.scrollTop + element.clientHeight) {
      scrollTo(band.top + band.height - element.clientHeight);
    }
    // Only a move of the person scrolls.
  }, [moved]);

  useImperativeHandle(ref, () => ({
    move(intent) {
      const now = selected === undefined ? -1 : (places.get(selected) ?? -1);
      const last = cells.length - 1;
      if (last === -1) return false;
      const rows = bands.filter((band) => band.kind === "cells");
      const row = rows.findIndex((band) => has(band, selected));
      const column = rows[row]?.cells.findIndex((cell) => cell.key === selected) ?? 0;
      const perPage = Math.max(1, Math.floor(height / (rows[0]?.height || 1)));
      const down = (count: number) => {
        const target = rows[Math.min(rows.length - 1, Math.max(0, row + count))];
        // A step of the same length also where the rows have other columns.
        const share = (column + 0.5) / (rows[row]?.layout.columns ?? 1);
        const next = Math.floor(share * (target?.layout.columns ?? 1));
        return target?.cells[Math.min(target.cells.length - 1, next)];
      };
      const steps: { [name: string]: () => Cell | undefined } = {
        left: () => cells[Math.max(0, now - 1)],
        right: () => cells[Math.min(last, now + 1)],
        next: () => (now === -1 ? cells[0] : down(1)),
        previous: () => (now === -1 ? cells[last] : down(-1)),
        "next-page": () => (now === -1 ? cells[0] : down(perPage)),
        "previous-page": () => (now === -1 ? cells[0] : down(-perPage)),
        first: () => cells[0],
        last: () => cells[last],
      };
      const target = steps[intent]?.();
      if (!target) return false;
      model.select(node, target.key);
      setMoved((count) => count + 1);
      return true;
    },
  }));

  const shown = bands.filter(
    (band, index) =>
      (bands[index + SPARE] ?? band).top + (bands[index + SPARE] ?? band).height >= top &&
      (bands[index - SPARE] ?? band).top <= top + height,
  );
  useLayoutEffect(() => {
    if (height > 0 && top + height >= total - height / 2) onMore?.();
  }, [top, height, total, onMore]);

  return (
    <div className="scroll">
      <div
        ref={box}
        id={`items-${node.id}`}
        className="cells"
        role="listbox"
        aria-label={node.title ?? model.title}
        aria-busy={model.state.state === "loading" || undefined}
        aria-activedescendant={
          focusable && selected !== undefined ? `item-${node.id}-${selected}` : undefined
        }
        tabIndex={focusable ? 0 : -1}
        onScroll={(event) => setTop(event.currentTarget.scrollTop)}
        onMouseDown={(event) => {
          if (!focusable) event.preventDefault();
        }}
      >
        <div className="cells-all" style={{ "--height": `${total}px` } as CSSProperties}>
          {shown.map((band) => {
            const style = { "--top": `${band.top}px` } as CSSProperties;
            if (band.kind === "heading") {
              return (
                <div key={band.top} className="cells-heading" style={style} role="presentation">
                  <span className="row-heading-title">{band.group.title}</span>
                  {band.group.subtitle && (
                    <span className="row-subtitle">{band.group.subtitle}</span>
                  )}
                </div>
              );
            }
            if (band.kind === "status") {
              return (
                <div key="status" className="cells-heading" style={style} role="presentation">
                  {status && (
                    <>
                      <ToneSign tone={status.tone} />
                      <span className="row-subtitle">{status.words(surroundings)}</span>
                    </>
                  )}
                </div>
              );
            }
            const { layout } = band;
            const shape = {
              ...style,
              "--columns": layout.columns,
              "--shape": `${layout.shape[0]} / ${layout.shape[1]}`,
            } as CSSProperties;
            return (
              <div key={band.top} className="cells-row" style={shape} role="presentation">
                {band.cells.map((cell) => (
                  <div
                    key={cell.key}
                    id={`item-${node.id}-${cell.key}`}
                    className="cell"
                    role="option"
                    aria-selected={cell.key === selected}
                    aria-label={wordsOf(cell, places.get(cell.key) ?? 0)}
                    aria-posinset={(places.get(cell.key) ?? 0) + 1}
                    aria-setsize={cells.length}
                    onPointerMove={(event) => {
                      const last = pointer.current;
                      pointer.current = { x: event.screenX, y: event.screenY };
                      const hasMoved =
                        last && (last.x !== event.screenX || last.y !== event.screenY);
                      if (hasMoved) model.select(node, cell.key);
                    }}
                    onClick={(event) => {
                      const isKnown = cell.key === selected || event.detail === 0;
                      model.select(node, cell.key);
                      if (isKnown) onRun();
                    }}
                  >
                    <span
                      className="cell-picture"
                      data-fit={layout.fit}
                      data-inset={layout.inset}
                      title={cell.picture_words ?? undefined}
                    >
                      <PictureView large picture={cell.picture} />
                    </span>
                    {(cell.title || cell.accessory) && (
                      <span className="cell-title">
                        <span className="cell-words">{cell.title}</span>
                        {cell.accessory && <Accessories of={[cell.accessory]} />}
                      </span>
                    )}
                    {cell.subtitle && <span className="cell-subtitle">{cell.subtitle}</span>}
                  </div>
                ))}
              </div>
            );
          })}
        </div>
      </div>
      <ScrollBar of={box} />
    </div>
  );
}

function has(band: Band, key: string | undefined): boolean {
  return band.kind === "cells" && band.cells.some((cell) => cell.key === key);
}

/** What a screen reader says about a cell. Without any words it is told by its
 * place. */
function wordsOf(cell: Cell, place: number): string {
  const parts = [cell.title, cell.subtitle, cell.picture_words];
  const words = [...parts, ...(cell.accessory ? accessoryWords([cell.accessory]) : [])];
  return words.filter(Boolean).join(". ") || `Picture ${place + 1}`;
}

/** Puts the cells in rows and gives each row its place. */
function bandsOf(
  groups: readonly Group[],
  usual: GridLayout,
  width: number,
  hasStatus: boolean,
): { bands: Band[]; total: number } {
  const gap = tokenPixels("--sneck-space-3");
  const side = tokenPixels("--sneck-space-5");
  const line = tokenPixels("--sneck-size-small-line");
  const small = tokenPixels("--sneck-space-1");
  const row = tokenPixels("--sneck-window-row");
  const bands: Band[] = [];
  let top = small;
  for (const group of groups) {
    const layout = group.layout ?? usual;
    const cells = group.items as Cell[];
    if (group.title) {
      bands.push({ kind: "heading", top, height: row, group });
      top += row;
    }
    const cell = (width - 2 * side - gap * (layout.columns - 1)) / layout.columns;
    const picture = Math.max(0, (cell * layout.shape[1]) / layout.shape[0]);
    const lines =
      Number(cells.some(({ title, accessory }) => title || accessory)) +
      Number(cells.some(({ subtitle }) => subtitle));
    const height = picture + (lines > 0 ? lines * line + small : 0) + gap;
    for (let at = 0; at < cells.length; at += layout.columns) {
      bands.push({
        kind: "cells",
        top,
        height,
        cells: cells.slice(at, at + layout.columns),
        layout,
      });
      top += height;
    }
  }
  if (hasStatus && bands.length > 0) {
    bands.push({ kind: "status", top, height: row });
    top += row;
  }
  return { bands, total: top };
}
