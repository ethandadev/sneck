import type { Reach } from "@sneck/contracts";
import {
  type CSSProperties,
  type ReactNode,
  type Ref,
  useCallback,
  useImperativeHandle,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { Bar } from "./Bar";
import { ScrollBar } from "./ScrollBar";
import { useSize } from "./measure";

/** `--sneck-window-row` as a number, which a test compares. */
export const ROW_HEIGHT = 40;
// Rows drawn above and below the visible ones, so that scrolling shows no gaps.
const SPARE = 6;

export interface RowsHandle {
  /** The place of the nth row that is visible as a whole, counting from 0. */
  visible(n: number): number;
  /** How many whole rows fit. */
  page(): number;
}

export interface RowProps {
  key: string;
  id: string;
  /** Headings are no items: they cannot be selected or pressed. */
  heading: boolean;
  content: ReactNode;
  /** The words a screen reader gets instead of the content. */
  words?: string | undefined;
  /** What a pointer can find out about the row, for a screen reader. */
  about?: string | undefined;
}

interface Props {
  ref?: Ref<RowsHandle>;
  id: string;
  label: string;
  count: number;
  /** Called only for rows near the visible ones. */
  row(index: number): RowProps;
  /** The place of a row among the items, without headings. Counts from 1. */
  position?(index: number): number;
  /** How many items there are, without headings. */
  total?: number;
  selected?: number | undefined;
  reach?: Reach | undefined;
  /** Enter does not run the selected row, so it gets an outline and no bar. */
  quiet?: boolean;
  /** The selection came from a single arrow press, so its bar may ease. */
  eases?: boolean;
  /** Changes when the list has to start at its top again. */
  restart?: unknown;
  /** Changes when the person moved the selection, so that it scrolls into
   * view. A selection that only follows its item does not scroll. */
  moved?: unknown;
  busy?: boolean;
  /** Takes the keyboard itself, where no field above the list has it. */
  focusable?: boolean;
  /** The pointer really moved onto a row. */
  onPoint?(index: number): void;
  onPress(index: number): void;
  /** The last rows are near. */
  onEnd?: (() => void) | undefined;
}

/** A list of rows of one height that draws only the visible ones, so its length
 * does not matter. The keyboard focus stays where the person types, and the
 * list only marks its selected row. */
export function Rows({
  ref,
  id,
  label,
  count,
  row,
  position = (index) => index + 1,
  total = count,
  selected,
  reach = "computer",
  quiet = false,
  eases = false,
  restart,
  moved,
  busy = false,
  focusable = false,
  onPoint,
  onPress,
  onEnd,
}: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState(0);
  const { height } = useSize(box);
  const [pressing, setPressing] = useState<string>();
  const pointer = useRef<{ x: number; y: number }>(undefined);
  const before = useRef<{ key: string; index: number }>(undefined);

  const scrollTo = useCallback((place: number) => {
    if (!box.current) return;
    box.current.scrollTop = place;
    setTop(box.current.scrollTop);
  }, []);

  useLayoutEffect(() => scrollTo(0), [restart, scrollTo]);

  const selectedRow = selected === undefined ? undefined : row(selected);
  const selectedKey = selectedRow?.key;
  // Rows that arrive above the selected one must not push it away under the
  // eyes of someone who has scrolled.
  useLayoutEffect(() => {
    const old = before.current;
    if (selected !== undefined && selectedKey !== undefined) {
      if (old?.key === selectedKey && old.index !== selected && (box.current?.scrollTop ?? 0) > 0) {
        scrollTo((box.current?.scrollTop ?? 0) + (selected - old.index) * ROW_HEIGHT);
      }
      before.current = { key: selectedKey, index: selected };
    } else {
      before.current = undefined;
    }
  }, [selected, selectedKey, scrollTo]);

  useLayoutEffect(() => {
    const element = box.current;
    if (!element || selected === undefined || moved === undefined) return;
    // The heading of the first item comes along.
    const first = selected > 0 && row(selected - 1).heading ? selected - 1 : selected;
    const start = first * ROW_HEIGHT;
    // What stands below the last item comes along too, such as what is missing.
    const end = (position(selected) === total ? count : selected + 1) * ROW_HEIGHT;
    if (start < element.scrollTop) scrollTo(start);
    else if (end > element.scrollTop + element.clientHeight) scrollTo(end - element.clientHeight);
    // Only a move of the person scrolls, and not every new list.
  }, [moved]);

  // A message below the list takes room from it, but not the selected row.
  const lastHeight = useRef(height);
  useLayoutEffect(() => {
    const old = lastHeight.current;
    lastHeight.current = height;
    if (selected === undefined || height >= old) return;
    const end = (selected + 1) * ROW_HEIGHT;
    const place = box.current?.scrollTop ?? 0;
    if (end <= place + old && end > place + height) scrollTo(end - height);
    // Only a new height counts.
  }, [height]);

  useImperativeHandle(ref, () => ({
    visible: (n) => Math.ceil((box.current?.scrollTop ?? 0) / ROW_HEIGHT) + n,
    page: () => Math.max(1, Math.floor((box.current?.clientHeight ?? 0) / ROW_HEIGHT)),
  }));

  const from = Math.max(0, Math.floor(top / ROW_HEIGHT) - SPARE);
  const to = Math.min(count, Math.ceil((top + height) / ROW_HEIGHT) + SPARE);
  useLayoutEffect(() => {
    if (count > 0 && to === count) onEnd?.();
  }, [count, to, onEnd]);

  const places = Array.from({ length: Math.max(0, to - from) }, (_, i) => from + i);
  // The selected row stays in the page, because the field above points to it.
  if (selected !== undefined && (selected < from || selected >= to)) places.push(selected);

  return (
    <div className="scroll">
      <div
        ref={box}
        id={id}
        className="rows"
        data-marked={selected !== undefined || undefined}
        role="listbox"
        aria-label={label}
        aria-busy={busy || undefined}
        aria-activedescendant={focusable ? selectedRow?.id : undefined}
        // Scrolling with the keyboard is done by moving the selection.
        tabIndex={focusable ? 0 : -1}
        onScroll={(event) => setTop(event.currentTarget.scrollTop)}
        // Keeps the keyboard where the person types.
        onMouseDown={(event) => {
          if (!focusable) event.preventDefault();
        }}
        onPointerLeave={() => setPressing(undefined)}
      >
        <div className="rows-all" style={{ "--rows": count } as CSSProperties}>
          {selected !== undefined && (
            <div className="rows-bar" style={{ "--at": selected } as CSSProperties}>
              {quiet ? (
                <span className="rows-outline" aria-hidden />
              ) : (
                <Bar
                  reach={reach}
                  eases={eases}
                  state={pressing !== undefined && pressing === selectedKey ? "pressed" : undefined}
                />
              )}
            </div>
          )}
          {places.map((index) => {
            const { key, id: rowId, heading, content, words, about } = row(index);
            const at = { "--at": index } as CSSProperties;
            if (heading) {
              return (
                <div key={key} className="row row-heading" style={at} role="presentation">
                  {content}
                </div>
              );
            }
            return (
              <div
                key={key}
                id={rowId}
                className="row"
                style={at}
                role="option"
                aria-selected={index === selected}
                aria-label={words}
                aria-description={about || undefined}
                aria-posinset={position(index)}
                aria-setsize={total}
                onPointerMove={(event) => {
                  const last = pointer.current;
                  pointer.current = { x: event.screenX, y: event.screenY };
                  // Rows that move under a resting pointer report a move too.
                  if (last && (last.x !== event.screenX || last.y !== event.screenY)) onPoint?.(index);
                }}
                onPointerDown={(event) => {
                  if (event.button === 0) setPressing(key);
                }}
                onPointerUp={(event) => {
                  if (event.button !== 0 || pressing !== key) return;
                  setPressing(undefined);
                  // A row that slid under a resting pointer is not the one the
                  // person saw there, so the first press only selects it.
                  if (index === selected || event.pointerType !== "mouse") onPress(index);
                  else onPoint?.(index);
                }}
                onClick={(event) => {
                  // Without a pointer it comes from a screen reader.
                  if (event.detail === 0) onPress(index);
                }}
              >
                {content}
              </div>
            );
          })}
        </div>
      </div>
      <ScrollBar of={box} />
    </div>
  );
}
