import type { Generation } from "@sneck/contracts";
import { ChevronRight, Search } from "lucide-react";
import {
  type CSSProperties,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { useKeys } from "../keys/desk";
import { matches } from "../keys/press";
import { ReachSign } from "../kit/Bar";
import { Icon } from "../kit/Icon";
import { Keys } from "../kit/Keys";
import { Rows, type RowsHandle } from "../kit/Rows";
import { PictureView } from "./Pictures";
import { SETTLE_MS, type ViewModel } from "./model";
import { effectOf, useView } from "./tools";
import { type NodeOf, type Nodes, type PanelLine, panelLines } from "./tree";

type Entry = NodeOf<"panel-action"> | NodeOf<"panel-menu">;

/** Everything that can be done with an item or a page. */
export function Panel({
  panel,
  startIn,
  onRun,
  onClose,
}: {
  panel: NodeOf<"action-panel">;
  /** A menu whose keys were pressed. */
  startIn?: NodeOf<"panel-menu"> | undefined;
  onRun: (action: NodeOf<"panel-action">) => void;
  onClose: () => void;
}) {
  const { model } = useView();
  const [path, setPath] = useState(() => (startIn ? menusTo(model.nodes, panel, startIn.id) : []));
  // Each menu tells its owner once that it is on the screen.
  const opened = useRef(new Set(startIn && [startIn.id]));
  const [text, setText] = useState("");
  const [chosen, setChosen] = useState<number>();
  const [moved, setMoved] = useState(0);
  const list = useRef<RowsHandle>(null);
  const field = useRef<HTMLInputElement>(null);
  const [before] = useState(() => document.activeElement);
  useLayoutEffect(() => {
    field.current?.focus();
    return () => {
      if (before instanceof HTMLElement) before.focus({ preventScroll: true });
    };
  }, [before]);
  const open = path.at(-1);
  const menu = open === undefined ? undefined : model.nodes.get(open);
  const parent = menu?.kind === "panel-menu" ? menu : panel;
  const lines = useMemo(
    () => panelLines(model.nodes, parent, text),
    [model.nodes, parent, text],
  );
  const entries = lines.flatMap((line) => (line.kind === "entry" ? [line.node] : []));
  const active =
    entries.find((entry) => entry.id === chosen) ??
    entries.find((entry) => entry.selected) ??
    entries[0];
  const at = lines.findIndex((line) => line.kind === "entry" && line.node === active);

  // Entries that come late never move what was active, and Enter waits a moment
  // after they changed it all the same.
  const [asked, setAsked] = useState<Generation>(0);
  const isAnswered = model.hasAnswered(asked);
  const shown = useRef<number>(undefined);
  const byPerson = useRef(true);
  const movedAt = useRef(-Infinity);
  useLayoutEffect(() => {
    if (active?.id !== shown.current && !byPerson.current) movedAt.current = performance.now();
    shown.current = active?.id;
    byPerson.current = false;
    if (isAnswered && active && active.id !== chosen) setChosen(active.id);
  });
  const choose = (id: number | undefined) => {
    if (id !== chosen) byPerson.current = true;
    setChosen(id);
  };
  const isSettled = () => isAnswered && performance.now() - movedAt.current >= SETTLE_MS;

  const tell = (next: Entry | undefined) => {
    if (next?.kind !== "panel-menu" || opened.current.has(next.id)) return;
    opened.current.add(next.id);
    openMenu(model, next);
  };
  // A menu that its owner filters would come back without what was typed, but
  // still filtered by it.
  const clear = () => {
    if (text !== "" && parent.kind === "panel-menu" && parent.on_search) {
      model.use(parent.on_search, { kind: "value", value: "" });
    }
    setText("");
  };
  const clearLast = useRef(clear);
  useEffect(() => {
    clearLast.current = clear;
  });
  useEffect(() => () => clearLast.current(), []);
  const enter = (next: NodeOf<"panel-menu">) => {
    // Its keys work from every other menu as well.
    setPath(menusTo(model.nodes, panel, next.id));
    clear();
    choose(undefined);
    opened.current.delete(next.id);
    tell(next);
  };
  const back = () => {
    if (path.length === 0) onClose();
    else {
      setPath(path.slice(0, -1));
      choose(path.at(-1));
      clear();
      // Keys can lead straight into a menu inside of this one.
      const around = model.nodes.get(path.at(-2) ?? -1);
      if (around?.kind === "panel-menu") tell(around);
    }
  };
  const run = (entry: Entry | undefined) => {
    if (entry?.kind === "panel-menu") enter(entry);
    else if (entry) onRun(entry);
  };
  const go = (step: number) => {
    const now = active ? entries.indexOf(active) : -1;
    const next = entries[Math.min(entries.length - 1, Math.max(0, now + step))];
    choose(next?.id);
    setMoved((count) => count + 1);
  };

  useKeys({
    place: "panel",
    act(intent, press) {
      const page = list.current?.page() ?? 1;
      switch (intent) {
        case "next":
          go(1);
          return true;
        case "previous":
          go(-1);
          return true;
        case "next-page":
          go(page);
          return true;
        case "previous-page":
          go(-page);
          return true;
        case "right":
          if (text !== "" || active?.kind !== "panel-menu") return false;
          enter(active);
          return true;
        case "left":
          if (text !== "" || path.length === 0) return false;
          back();
          return true;
        case "leave":
          if (press.key === "escape") back();
          else onClose();
          return true;
        case "run":
          if (!press.repeat && isSettled()) run(active);
          return true;
        default:
          return false;
      }
    },
    combo(press) {
      return press.held.size > 0 && runKeys(model, panel, press, run);
    },
  });

  const id = `panel-${panel.id}`;
  const does =
    active?.kind === "panel-action" ? effectOf(model, active.on_run).does : "Shows more actions.";
  const everything = useMemo(() => panelLines(model.nodes, parent), [model.nodes, parent]);
  return (
    <div className="panel" role="dialog" aria-label={parent.title ?? "Actions"}>
      <label className="menu-search">
        <Icon of={Search} />
        <span className="unseen">Find an action</span>
        <input
          ref={field}
          className="menu-field"
          role="combobox"
          aria-expanded={lines.length > 0}
          aria-controls={lines.length > 0 ? id : undefined}
          aria-activedescendant={at === -1 ? undefined : `${id}-${at}`}
          placeholder={parent.title ?? "Find an action"}
          value={text}
          autoComplete="off"
          spellCheck={false}
          onChange={(event) => {
            const next = event.currentTarget.value;
            setText(next);
            choose(undefined);
            if (parent.kind === "panel-menu" && parent.on_search) {
              setAsked(model.ask(parent.on_search, next));
            }
          }}
        />
      </label>
      <div
        className="panel-lines"
        style={{ "--lines": Math.max(1, everything.length) } as CSSProperties}
      >
      {lines.length === 0 ? (
        <p className="menu-empty" role="status">
          {(parent.kind === "panel-menu" && parent.loading) || !isAnswered
            ? "Loading the actions"
            : text === ""
              ? "There are no actions here"
              : `No action is called ${text}`}
        </p>
      ) : (
        <Rows
          ref={list}
          id={id}
          label={parent.title ?? "Actions"}
          count={lines.length}
          total={entries.length}
          position={(index) => {
            const line = lines[index];
            return line?.kind === "entry" ? entries.indexOf(line.node) + 1 : 0;
          }}
          selected={at === -1 ? undefined : at}
          moved={moved}
          restart={`${path.join()}:${text}`}
          onPoint={(index) => {
            const line = lines[index];
            if (line?.kind === "entry") choose(line.node.id);
          }}
          onPress={(index) => {
            const line = lines[index];
            if (line?.kind === "entry" && isSettled()) run(line.node);
          }}
          row={(index) => {
            const line = lines[index] as PanelLine;
            const rowId = `${id}-${index}`;
            if (line.kind === "heading") {
              const content = <span className="row-heading-title">{line.title}</span>;
              return { key: rowId, id: rowId, heading: true, content };
            }
            return {
              key: `entry-${line.node.id}`,
              id: rowId,
              heading: false,
              content: <EntryRow entry={line.node} selected={line.node === active} />,
            };
          }}
        />
      )}
      </div>
      <p className="panel-does">{active && does}</p>
    </div>
  );
}

function EntryRow({ entry, selected }: { entry: Entry; selected: boolean }) {
  const { model } = useView();
  const isAction = entry.kind === "panel-action";
  return (
    <span
      className="menu-row"
      data-selected={selected || undefined}
      data-tone={isAction && entry.style === "danger" ? "danger" : undefined}
    >
      <span className="menu-check">
        {entry.picture && <PictureView picture={entry.picture} />}
      </span>
      <span className="row-title">{entry.title}</span>
      <span className="row-space" />
      {entry.keys && <Keys combo={entry.keys} />}
      <span className="row-enter" data-hidden={!selected || undefined}>
        Enter
      </span>
      {isAction && model.isExtension ? null : isAction ? (
        <span className="menu-sign">
          <ReachSign reach={effectOf(model, entry.on_run).reach} />
        </span>
      ) : (
        <Icon of={ChevronRight} />
      )}
    </span>
  );
}

/** The menus from a panel down to this one, which is the last of them. */
function menusTo(nodes: Nodes, parent: Parameters<typeof panelLines>[1], id: number): number[] {
  for (const line of panelLines(nodes, parent)) {
    if (line.kind !== "entry" || line.node.kind !== "panel-menu") continue;
    if (line.node.id === id) return [id];
    const rest = menusTo(nodes, line.node, id);
    if (rest.length > 0) return [line.node.id, ...rest];
  }
  return [];
}

/** Tells the owner of a menu that it opened, so that it can fill it now. */
export function openMenu(model: ViewModel, menu: NodeOf<"panel-menu">): void {
  if (menu.on_open) model.use(menu.on_open, { kind: "none" });
}

/** Runs the entry of a panel that has these keys. */
export function runKeys(
  model: ViewModel,
  parent: NodeOf<"action-panel"> | NodeOf<"panel-menu">,
  press: Parameters<typeof matches>[0],
  run: (entry: Entry) => unknown,
): boolean {
  for (const line of panelLines(model.nodes, parent)) {
    if (line.kind !== "entry") continue;
    if (line.node.keys && matches(press, line.node.keys)) {
      if (!press.repeat) run(line.node);
      return true;
    }
    if (line.node.kind === "panel-menu" && runKeys(model, line.node, press, run)) return true;
  }
  return false;
}
