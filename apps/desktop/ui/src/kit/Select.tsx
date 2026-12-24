import { Check, ChevronDown, Search } from "lucide-react";
import { type ReactNode, useEffect, useId, useMemo, useRef, useState } from "react";
import { whenLeaving } from "../core/leaving";
import { useKeys } from "../keys/desk";
import type { FieldIds } from "./Field";
import { Icon } from "./Icon";
import { filterRanked } from "./match";
import { Popup } from "./Popup";
import { Rows, type RowsHandle } from "./Rows";

export interface Option {
  value: string;
  title: string;
  picture?: ReactNode;
  keywords?: readonly string[];
  /** The heading above it, for the first option of a group. */
  heading?: string | undefined;
}

interface Props extends Partial<FieldIds> {
  options: readonly Option[];
  /** The chosen values. A select with one choice has at most one. */
  value: readonly string[];
  several?: boolean;
  onChoose: (value: string) => void;
  hint?: string;
  /** Offers a field to find an option. */
  search?: { hint: string; onType?: ((text: string) => void) | undefined; ownerFilters: boolean };
  loading?: boolean;
  onLeave?: (() => void) | undefined;
  /** Opens it from outside whenever this changes. */
  openRequest?: number;
  /** The words of the button, for a select without a visible label. */
  name?: string | undefined;
  children?: ReactNode;
}

type Line = { heading: string } | { option: Option; position: number };

/** One or several choices from a list. */
export function Select({
  options,
  value,
  several = false,
  onChoose,
  hint = "Choose",
  search,
  loading = false,
  onLeave,
  openRequest = 0,
  name,
  children,
  ...ids
}: Props) {
  const [isOpen, setIsOpen] = useState(false);
  const [text, setText] = useState("");
  const [active, setActive] = useState<string>();
  const [moved, setMoved] = useState(0);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<RowsHandle>(null);
  const listId = `${useId()}-options`;
  const chosen = options.filter((option) => value.includes(option.value));

  const found = useMemo(
    () => (search?.ownerFilters || text === "" ? options : filterRanked(options, text, wordsOf)),
    [options, text, search?.ownerFilters],
  );
  const lines = useMemo(() => {
    const all: Line[] = [];
    found.forEach((option, position) => {
      if (option.heading && text === "") all.push({ heading: option.heading });
      all.push({ option, position });
    });
    return all;
  }, [found, text]);
  const at = lines.findIndex((line) => "option" in line && line.option.value === active);

  // Where the keyboard was. Beside a search field it stays with that field.
  const before = useRef<HTMLElement>(null);
  const open = () => {
    if (ids["aria-disabled"] || loading) return;
    const focused = document.activeElement;
    before.current = focused instanceof HTMLElement ? focused : null;
    button.current?.focus();
    setText("");
    setActive(value[0] ?? options[0]?.value);
    setMoved((count) => count + 1);
    setIsOpen(true);
  };
  const close = () => {
    setIsOpen(false);
    if (text !== "") search?.onType?.("");
    const back = before.current?.isConnected ? before.current : button.current;
    back?.focus();
    if (back !== button.current && onLeave) whenLeaving(onLeave);
  };
  const choose = (option: Option) => {
    // Choosing what is chosen already changes nothing.
    if (several || !value.includes(option.value)) onChoose(option.value);
    if (!several) close();
  };
  const go = (step: number) => {
    const places = found.map((option) => option.value);
    const now = active === undefined ? -1 : places.indexOf(active);
    const next = places[Math.min(places.length - 1, Math.max(0, now + step))];
    if (next !== undefined) setActive(next);
    setMoved((count) => count + 1);
  };

  const firstRequest = useRef(openRequest);
  useEffect(() => {
    if (openRequest !== firstRequest.current) open();
    // Only a new request opens it.
  }, [openRequest]);

  useKeys(
    {
      place: "menu",
      act(intent, press) {
        const page = list.current?.page() ?? 1;
        if (intent === "next") go(1);
        else if (intent === "previous") go(-1);
        else if (intent === "next-page") go(page);
        else if (intent === "previous-page") go(-page);
        else if (intent === "leave") close();
        else if (intent === "run") {
          const line = lines[at];
          if (press.key === "tab" && several) close();
          else if (line && "option" in line && !press.repeat) choose(line.option);
          else if (press.key === "tab") close();
        }
        return true;
      },
    },
    isOpen,
  );

  return (
    <div className="select">
      <button
        {...ids}
        ref={button}
        type="button"
        tabIndex={0}
        role="combobox"
        className="input select-button"
        aria-label={name}
        aria-haspopup="listbox"
        aria-expanded={isOpen}
        aria-controls={isOpen && lines.length > 0 ? listId : undefined}
        aria-activedescendant={isOpen && !search && at >= 0 ? `${listId}-${at}` : undefined}
        aria-disabled={ids["aria-disabled"] || loading || undefined}
        aria-busy={ids["aria-busy"] || loading || undefined}
        onClick={() => (isOpen ? close() : open())}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown" && !isOpen && event.altKey) open();
        }}
        onBlur={() => {
          if (!isOpen && onLeave) whenLeaving(onLeave);
        }}
      >
        {children ?? (
          <span className="select-value" data-empty={chosen.length === 0 || undefined}>
            {!several && chosen[0]?.picture}
            <span className="select-words">
              {loading ? "Loading" : chosen.map((option) => option.title).join(", ") || hint}
            </span>
          </span>
        )}
        <Icon of={ChevronDown} />
      </button>
      {isOpen && (
        <Popup anchor={button} wide={search !== undefined} onClose={close}>
          {search && (
            <label className="menu-search">
              <Icon of={Search} />
              <span className="unseen">{search.hint}</span>
              <input
                className="menu-field"
                // The list belongs to it for as long as the menu is open.
                autoFocus
                role="combobox"
                aria-expanded={lines.length > 0}
                aria-controls={lines.length > 0 ? listId : undefined}
                aria-activedescendant={at >= 0 ? `${listId}-${at}` : undefined}
                placeholder={search.hint}
                value={text}
                autoComplete="off"
                spellCheck={false}
                onChange={(event) => {
                  const next = event.currentTarget.value;
                  setText(next);
                  search.onType?.(next);
                  const best = search.ownerFilters ? options : filterRanked(options, next, wordsOf);
                  setActive(best[0]?.value);
                }}
              />
            </label>
          )}
          {lines.length === 0 ? (
            <p className="menu-empty">Nothing matches {text}</p>
          ) : (
            <Rows
              ref={list}
              id={listId}
              label={name ?? "Choices"}
              count={lines.length}
              total={found.length}
              position={(index) => {
                const line = lines[index];
                return line && "option" in line ? line.position + 1 : 0;
              }}
              selected={at >= 0 ? at : undefined}
              moved={moved}
              restart={text}
              onPoint={(index) => {
                const line = lines[index];
                if (line && "option" in line) setActive(line.option.value);
              }}
              onPress={(index) => {
                const line = lines[index];
                if (line && "option" in line) choose(line.option);
              }}
              row={(index) => {
                const line = lines[index] as Line;
                if ("heading" in line) {
                  return {
                    key: `heading-${index}`,
                    id: `${listId}-${index}`,
                    heading: true,
                    content: <span className="row-heading-title">{line.heading}</span>,
                  };
                }
                const { option } = line;
                return {
                  key: option.value,
                  id: `${listId}-${index}`,
                  heading: false,
                  content: (
                    <span className="menu-row" data-selected={option.value === active || undefined}>
                      <span className="menu-check">
                        {value.includes(option.value) && <Icon of={Check} />}
                      </span>
                      {option.picture}
                      <span className="row-title">{option.title}</span>
                      {value.includes(option.value) && <span className="unseen">, chosen</span>}
                    </span>
                  ),
                };
              }}
            />
          )}
        </Popup>
      )}
    </div>
  );
}

function wordsOf(option: Option): readonly string[] {
  return [option.title, ...(option.keywords ?? [])];
}
