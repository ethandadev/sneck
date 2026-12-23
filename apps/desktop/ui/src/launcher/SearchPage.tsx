import type { Row } from "@sneck/contracts";
import {
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { explain } from "../core/problem";
import { useSurroundings } from "../core/system";
import { useKeys } from "../keys/desk";
import { movePart } from "../keys/parts";
import { mainModifier } from "../keys/press";
import { Frame, Head } from "../kit/Frame";
import { LeaveMark } from "../kit/Leave";
import { ToneSign } from "../kit/Message";
import { RowContent } from "../kit/RowContent";
import { Rows, type RowsHandle } from "../kit/Rows";
import { EmptyState, FailedState, Skeleton } from "../kit/State";
import { PictureView } from "../view/Pictures";
import { useRested } from "../view/ViewPage";
import type { Launcher } from "./launcher";

type Line = { kind: "row"; row: Row } | { kind: "failed"; at: number } | { kind: "waiting" };

/** The first page: what the person types, and what was found. */
export function SearchPage({
  launcher,
  cover,
  note,
}: {
  launcher: Launcher;
  cover?: ReactNode;
  note?: ReactNode;
}) {
  const { search } = launcher;
  useSyncExternalStore(search.subscribe, search.version);
  const surroundings = useSurroundings();
  const list = useRef<RowsHandle>(null);
  const field = useRef<HTMLInputElement>(null);
  const marks = useRef<HTMLDivElement>(null);
  const showsNumbers = useMainKey();
  const { rows, failed, waitingFor, inside, text } = search;
  const row = search.selectedRow;
  const rested = useRested(row?.key);
  // Set by the launcher, or by whatever closed a view.
  useLayoutEffect(() => {
    field.current?.focus();
    field.current?.select();
  }, [launcher.shown]);
  useLayoutEffect(() => field.current?.focus(), [inside]);

  const run = (chosen: Row | undefined) => {
    if (chosen) void launcher.run(chosen);
  };
  useKeys({
    place: "search",
    act(intent, press, number) {
      const page = list.current?.page() ?? 1;
      const later = (what: () => void) => search.whenCurrent(what);
      switch (intent) {
        case "run":
          // Holding Enter down never starts a second thing.
          if (!press.repeat) later(() => run(search.selectedRow));
          return true;
        case "pick-visible":
          if (!press.repeat) {
            later(() => run(search.rows[(list.current?.visible(0) ?? 0) + number - 1]));
          }
          return true;
        case "next":
          later(() => search.move(1, !press.repeat));
          return true;
        case "previous":
          later(() => search.move(-1, !press.repeat));
          return true;
        case "next-page":
          later(() => search.move(page, false));
          return true;
        case "previous-page":
          later(() => search.move(-page, false));
          return true;
        case "first":
        case "last":
          later(() => search.moveToEnd(intent));
          return true;
        case "more":
          later(() => search.enter());
          return true;
        case "leave":
          if (!press.repeat && !search.leave()) launcher.hide();
          return true;
        case "undo":
          return text === "" && launcher.undo();
        case "next-part":
          return movePart(1);
        case "previous-part":
          return movePart(-1);
        default:
          return false;
      }
    },
  });

  // The rows are not copied, because there can be very many.
  const tail: Line[] = failed.map((_, at) => ({ kind: "failed", at }));
  if (waitingFor.length > 0) tail.push({ kind: "waiting" });
  const lineAt = (index: number): Line | undefined => {
    const one = rows[index];
    return one ? { kind: "row", row: one } : tail[index - rows.length];
  };
  // A list without pictures keeps no room for them.
  const noPicture = useMemo(() => (rows.some((one) => one.picture) ? null : undefined), [rows]);
  const hint = inside ? `What else to do with ${inside.title}` : "Search actions, apps and files";
  const waitingWords = `Still looking in ${listWords(waitingFor)}`;
  const failedWords = (at: number) => {
    const source = failed[at];
    return source ? `${upper(source.name)}: ${explain(source.problem, surroundings).title}` : "";
  };
  return (
    <Frame cover={cover}>
      <Head
        onBack={inside && (() => search.leave())}
        sentence={
          <p>{row?.does ?? (rows.length > 0 ? "Press Down to pick a row, or type." : "")}</p>
        }
      >
        <div className="search">
          <h1 className="unseen">Sneck</h1>
          <div ref={marks} className="search-marks" aria-hidden>
            {marked(text, row, search.isCurrent)}
          </div>
          <input
            ref={field}
            className="search-field"
            role="combobox"
            aria-label={hint}
            aria-expanded={rows.length > 0}
            aria-controls="results"
            aria-autocomplete="list"
            aria-activedescendant={rested === undefined ? undefined : `result-${rested}`}
            placeholder={hint}
            value={text}
            autoComplete="off"
            autoCorrect="off"
            autoCapitalize="off"
            spellCheck={false}
            onScroll={(event) => {
              if (marks.current) marks.current.scrollLeft = event.currentTarget.scrollLeft;
            }}
            onChange={(event) => search.type(event.currentTarget.value)}
          />
        </div>
      </Head>
      <main
        className="content"
        onMouseDown={(event) => {
          // The keyboard stays in the field, wherever someone clicks.
          if (!(event.target as Element).closest("button")) event.preventDefault();
        }}
      >
        {rows.length > 0 ? (
          <Rows
            ref={list}
            id="results"
            label={inside ? "Actions" : "Results"}
            count={rows.length + tail.length}
            total={rows.length}
            selected={search.place === -1 ? undefined : search.place}
            reach={row?.reach}
            eases={search.eases}
            restart={search.generation}
            moved={search.moves}
            busy={waitingFor.length > 0}
            onPoint={(index) => {
              const line = lineAt(index);
              if (line?.kind === "row") search.select(line.row.key);
            }}
            onPress={(index) => {
              const line = lineAt(index);
              if (line?.kind !== "row") return;
              search.select(line.row.key);
              // Rows of an older text are not what the person asks for now.
              if (search.isCurrent) run(line.row);
            }}
            row={(index) => {
              const line = lineAt(index) as Line;
              if (line.kind !== "row") {
                const isWaiting = line.kind === "waiting";
                return {
                  key: isWaiting ? "waiting" : `failed-${line.at}`,
                  id: isWaiting ? "result-waiting" : `result-failed-${line.at}`,
                  heading: true,
                  content: (
                    <>
                      <ToneSign tone={isWaiting ? "working" : "danger"} />
                      <span className="row-subtitle">
                        {isWaiting ? waitingWords : failedWords(line.at)}
                      </span>
                    </>
                  ),
                };
              }
              const { row: one } = line;
              const isSelected = one.key === row?.key;
              const place = index - (list.current?.visible(0) ?? 0);
              return {
                key: `row-${one.key}`,
                id: `result-${one.key}`,
                heading: false,
                words: `${one.title}. ${one.does}`,
                content: (
                  <RowContent
                    picture={one.picture ? <PictureView picture={one.picture} /> : noPicture}
                    title={one.title}
                    matches={one.matches}
                    subtitle={one.subtitle}
                    enter={one.enter}
                    reach={one.reach}
                    selected={isSelected}
                    working={launcher.starting === one.key}
                    number={showsNumbers && place >= 0 && place < 9 ? place + 1 : undefined}
                  />
                ),
              };
            }}
          />
        ) : (
          <NoRows launcher={launcher} waiting={waitingFor.length > 0 ? waitingWords : undefined}>
            {failed.map((_, at) => (
              <p key={at}>{failedWords(at)}</p>
            ))}
          </NoRows>
        )}
        <p className="unseen" role="status">
          {rows.length > 0 && waitingFor.length > 0 ? waitingWords : ""}
        </p>
      </main>
      {note}
      <footer className="foot" />
    </Frame>
  );
}

function NoRows({
  launcher,
  waiting,
  children,
}: {
  launcher: Launcher;
  waiting: string | undefined;
  children: ReactNode;
}) {
  const { search, state } = launcher;
  if (state === "unreachable" && launcher.problem) {
    return <FailedState problem={launcher.problem} onRetry={() => void launcher.start()} />;
  }
  if (search.problem) {
    return <FailedState problem={search.problem} onRetry={() => search.retry()} />;
  }
  if (!search.isCurrent || search.revision === 0) return <LateSkeleton />;
  if (waiting) {
    return (
      <div role="status">
        <EmptyState title={waiting}>{children}</EmptyState>
      </div>
    );
  }
  const title =
    search.text !== ""
      ? `Nothing is called ${search.text}`
      : search.inside
        ? "There is nothing else to do with this"
        : "There is nothing to show yet";
  return (
    <div role="status">
      <EmptyState title={title}>
        {children}
        {search.text !== "" && <p>Try fewer letters or another word.</p>}
      </EmptyState>
    </div>
  );
}

/** Shapes instead of rows, but only if the rows take long. */
function LateSkeleton() {
  const [isLate, setIsLate] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setIsLate(true), 150);
    return () => clearTimeout(timer);
  }, []);
  return isLate ? <Skeleton shape="rows" count={8} /> : null;
}

/** The typed text, with the parts marked that Enter sends away. */
function marked(text: string, row: Row | undefined, isCurrent: boolean): ReactNode {
  if (!row || !isCurrent) return null;
  const parts: ReactNode[] = [];
  let done = 0;
  for (const { start, end } of row.leaves) {
    if (start < done || end > text.length) continue;
    parts.push(text.slice(done, start));
    parts.push(<LeaveMark key={start}>{text.slice(start, end)}</LeaveMark>);
    done = end;
  }
  return parts;
}

// Long enough that a shortcut shows nothing.
const NUMBERS_AFTER_MS = 300;

/** Whether the key that runs a row by its number is held on its own. */
function useMainKey(): boolean {
  const { system } = useSurroundings();
  const [isHeld, setIsHeld] = useState(false);
  useEffect(() => {
    const name = mainModifier(system) === "command" ? "Meta" : "Control";
    let timer: ReturnType<typeof setTimeout> | undefined;
    const end = () => {
      clearTimeout(timer);
      setIsHeld(false);
    };
    const down = (event: KeyboardEvent) => {
      if (event.key === name) {
        if (!event.repeat) timer = setTimeout(() => setIsHeld(true), NUMBERS_AFTER_MS);
      } else clearTimeout(timer);
    };
    const up = (event: KeyboardEvent) => {
      if (event.key === name) end();
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("blur", end);
    return () => {
      end();
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("blur", end);
    };
  }, [system]);
  return isHeld;
}

function listWords(words: readonly string[]): string {
  if (words.length < 2) return words[0] ?? "";
  return `${words.slice(0, -1).join(", ")} and ${words.at(-1)}`;
}

function upper(words: string): string {
  return words.charAt(0).toUpperCase() + words.slice(1);
}
