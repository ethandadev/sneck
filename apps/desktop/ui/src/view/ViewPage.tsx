import { type ReactNode, type Ref, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useSurroundings } from "../core/system";
import { useKeys } from "../keys/desk";
import { movePart } from "../keys/parts";
import { mainModifier } from "../keys/press";
import type { Place } from "../keys/rules";
import { ActionBar } from "../kit/ActionBar";
import { Button } from "../kit/Button";
import { Frame, Head } from "../kit/Frame";
import { Keys } from "../kit/Keys";
import { Notice } from "../kit/Message";
import { EmptyState, FailedLine, FailedState, Skeleton } from "../kit/State";
import { AlertPage } from "./AlertPage";
import { type Primary, primaryOf } from "./actions";
import { DetailPage, Part } from "./Details";
import { DropdownControl, firstControl, FormField } from "./Fields";
import { GridItems } from "./Grid";
import { type ItemsHandle, ListItems, statusOf } from "./Items";
import { isSettled, panelOf, type ViewModel } from "./model";
import { openMenu, Panel, runKeys } from "./Panel";
import { PictureView } from "./Pictures";
import { ToastLine } from "./ToastLine";
import { leavingFields, runAction, useView, ViewProvider, type ViewTools } from "./tools";
import { childOf, childrenOf, type Collection, isField, type NodeOf, panelLines } from "./tree";

export interface ViewPageProps {
  model: ViewModel;
  onLeave: () => void;
  /** Takes the last step back. False if there is none. */
  onUndo: () => boolean;
  openLink: (url: string) => void;
  onAskPermission: Parameters<typeof FailedState>[0]["onAskPermission"];
  /** Opens the view once more, where that is possible. */
  onReopen?: (() => void) | undefined;
  /** What happened, at the bottom. */
  note?: ReactNode;
  /** A question that comes before anything else. */
  cover?: ReactNode;
}

/** An open view: a built-in action or a command of an extension. */
export function ViewPage(props: ViewPageProps) {
  const { model, openLink } = props;
  const root = model.roots.at(-1);
  const tools: ViewTools = { model, root: root ?? -1, openLink };
  return (
    <ViewProvider value={tools}>
      {/* Another page starts with fresh scrolling and focus. */}
      <Page key={root} {...props} />
    </ViewProvider>
  );
}

function Page({ onLeave, onUndo, onAskPermission, onReopen, note, cover }: ViewPageProps) {
  const tools = useView();
  const { model } = tools;
  const { system } = useSurroundings();
  const [panelIn, setPanelIn] = useState<NodeOf<"panel-menu"> | true>();
  const [openChoice, setOpenChoice] = useState(0);
  const items = useRef<ItemsHandle>(null);
  const page = model.page;
  const panel = panelOf(model);
  const primary = primaryOf(model, panel);
  const list = page?.kind === "list" || page?.kind === "grid" ? page : undefined;
  const shown = list ? model.groups(list).length > 0 : page !== undefined;
  const isPlainList = list?.kind === "list" && !list.shows_detail;
  const rowIsBar = isPlainList && shown;
  const entries = panelLines(model.nodes, panel).filter((line) => line.kind === "entry").length;

  const run = (entry: Primary["action"] | undefined) => {
    if (entry?.kind === "panel-menu") {
      setPanelIn(entry);
      openMenu(model, entry);
    }
    if (entry?.kind === "panel-action") runAction(tools, entry);
  };
  const runPrimary = (position = 0) => {
    if (isSettled(model)) run(primaryOf(model, panelOf(model), position)?.action);
  };
  // The open panel belongs to the item that was selected then.
  const subject = list && model.selected(list);
  useEffect(() => setPanelIn(undefined), [subject]);

  useKeys({
    place: placeOf(page?.kind),
    act(intent, press) {
      switch (intent) {
        case "run":
          if (!press.repeat) runPrimary();
          return true;
        case "run-second":
          if (!press.repeat) runPrimary(1);
          return true;
        case "more":
          if (entries === 0) return false;
          setPanelIn(true);
          return true;
        case "leave":
          if (!press.repeat) onLeave();
          return true;
        case "undo":
          return onUndo();
        case "open-choice":
          setOpenChoice((count) => count + 1);
          return true;
        case "next-part":
          return movePart(1);
        case "previous-part":
          return movePart(-1);
        case "left":
        case "right":
          // The caret needs them while there is text to move in.
          if (list && model.text(list) !== "") return false;
          return items.current?.move(intent, press.repeat) ?? false;
        default:
          return items.current?.move(intent, press.repeat) ?? false;
      }
    },
    combo: (press) =>
      panel !== undefined && runKeys(model, panel, press, (entry) => isSettled(model) && run(entry)),
  });

  const title = (page && "title" in page && page.title) || model.title;
  const footed = !rowIsBar && primary !== undefined;
  return (
    <Frame
      dashed={model.isExtension}
      cover={
        cover ??
        (model.alert && (
          <AlertPage key={model.alert.on_answer} model={model} alert={model.alert} />
        ))
      }
    >
      <Head
        onBack={onLeave}
        end={
          list &&
          dropdownOf(tools, list) && (
            <DropdownControl
              node={dropdownOf(tools, list) as NodeOf<"dropdown">}
              openRequest={openChoice}
            />
          )
        }
        sentence={
          model.toast ? (
            <ToastLine
              toast={model.toast}
              isWorking={(handler) => model.working.has(handler)}
              onPress={(handler) => model.use(handler, { kind: "none" })}
              onClose={() => model.setToast(undefined)}
            />
          ) : (
            <Sentence primary={primary} />
          )
        }
        more={
          entries > 1 && (
            <Button
              kind="quiet"
              size="small"
              keys={{ held: [mainModifier(system)], key: "k" }}
              selected={panelIn !== undefined}
              onPress={() => setPanelIn(panelIn === undefined ? true : undefined)}
            >
              More actions
            </Button>
          )
        }
      >
        {list?.search ? (
          <SearchLine list={list} title={title} />
        ) : (
          <h1 className="head-title">{title}</h1>
        )}
      </Head>
      <main className="content" data-part>
        <Body items={items} onRun={() => runPrimary()} footed={footed} />
        <StateLine
          isListed={list !== undefined && shown}
          hasContent={shown}
          onRetry={primary ? () => runPrimary() : onReopen}
          onLeave={onLeave}
          onAskPermission={onAskPermission}
        />
        {/* What lies under the panel neither reacts nor scrolls. */}
        {panel && panelIn && (
          <div
            className="panel-behind"
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => setPanelIn(undefined)}
          />
        )}
        {panel && panelIn && (
          <Panel
            panel={panel}
            startIn={panelIn === true ? undefined : panelIn}
            onClose={() => setPanelIn(undefined)}
            onRun={(action) => {
              if (!isSettled(model)) return;
              setPanelIn(undefined);
              runAction(tools, action);
            }}
          />
        )}
      </main>
      {note}
      <footer className="foot" data-part>
        {footed && (
          <ActionBar
            title={primary.title}
            keys={
              page?.kind === "form" ? (
                <Keys combo={{ held: [mainModifier(system)], key: "enter" }} />
              ) : (
                "Enter"
              )
            }
            reach={primary.reach}
            isDanger={primary.isDanger}
            isWorking={primary.isWorking}
            onPress={() => runPrimary()}
          />
        )}
      </footer>
    </Frame>
  );
}

function placeOf(kind: string | undefined): Place {
  return kind === "grid" || kind === "form" || kind === "detail" ? kind : "list";
}

function dropdownOf({ model }: ViewTools, list: Collection): NodeOf<"dropdown"> | undefined {
  return childOf(model.nodes, list, "dropdown");
}

function Sentence({ primary }: { primary: Primary | undefined }) {
  const { model } = useView();
  if (model.isExtension) {
    return <p>This extension connects on its own. Sneck cannot see where.</p>;
  }
  return <p>{primary?.does}</p>;
}

// How long typing has to rest where the owner wants to wait for a pause.
const PAUSE_MS = 300;

function SearchLine({ list, title }: { list: Collection; title: string }) {
  const { model } = useView();
  const field = useRef<HTMLInputElement>(null);
  const pause = useRef<ReturnType<typeof setTimeout>>(undefined);
  useLayoutEffect(() => field.current?.focus(), []);
  useEffect(() => () => clearTimeout(pause.current), []);
  const active = useRested(model.selected(list));
  return (
    <div className="search">
      <h1 className="unseen">{title}</h1>
      <input
        ref={field}
        className="search-field"
        role="combobox"
        aria-label={list.search?.hint ?? `Search in ${title}`}
        aria-expanded={model.groups(list).length > 0}
        aria-controls={`items-${list.id}`}
        aria-activedescendant={active === undefined ? undefined : `item-${list.id}-${active}`}
        placeholder={list.search?.hint ?? title}
        value={model.text(list)}
        autoComplete="off"
        autoCorrect="off"
        autoCapitalize="off"
        spellCheck={false}
        onChange={(event) => {
          const waits = list.search?.wait_for_pause === true;
          model.type(list, event.currentTarget.value, !waits);
          clearTimeout(pause.current);
          if (waits) pause.current = setTimeout(() => model.reportText(list), PAUSE_MS);
        }}
      />
    </div>
  );
}

/** A value once it has not changed for a moment, so that a screen reader does
 * not start on every row that is passed. */
export function useRested<T>(value: T): T {
  const [rested, setRested] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setRested(value), PAUSE_MS);
    return () => clearTimeout(timer);
  }, [value]);
  return rested;
}

function Body({
  items,
  onRun,
  footed,
}: {
  items: Ref<ItemsHandle>;
  onRun: () => void;
  footed: boolean;
}) {
  const { model } = useView();
  const { page, state } = model;
  if (!page) {
    if (state.state === "failed") return null;
    return <Skeleton shape="rows" />;
  }
  switch (page.kind) {
    case "detail":
      return (
        <Scroller name={page.title ?? model.title}>
          <DetailPage node={page} />
        </Scroller>
      );
    case "form":
      return <FormPage node={page} items={items} onRun={onRun} />;
    case "list":
    case "grid":
      return <CollectionPage node={page} items={items} onRun={onRun} footed={footed} />;
    default:
      return null;
  }
}

/** Gives something the keyboard without a ring around all of it, until the
 * person leaves and comes back. */
function focusQuietly(element: HTMLElement | null): void {
  if (!element) return;
  element.dataset.quiet = "";
  element.addEventListener("blur", () => delete element.dataset.quiet, { once: true });
  element.focus({ preventScroll: true });
}

/** A page that scrolls as a whole. It takes the keyboard where nothing in it
 * does, so the arrows and Page Down work at once. */
function Scroller({ name, children }: { name: string; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => focusQuietly(box.current), []);
  return (
    <div ref={box} className="content-page" role="region" aria-label={name} tabIndex={0}>
      {children}
    </div>
  );
}

function FormPage({
  node,
  items,
  onRun,
}: {
  node: NodeOf<"form">;
  items: Ref<ItemsHandle>;
  onRun: () => void;
}) {
  const { model, root } = useView();
  const box = useRef<HTMLFormElement>(null);
  const leaves = leavingFields(model, root);
  const parts = childrenOf(model.nodes, node);
  const hasFields = parts.some(isField);
  useLayoutEffect(() => {
    if (model.focus) return;
    const first = firstControl(box.current);
    if (first) first.focus({ preventScroll: true });
    else focusQuietly(box.current);
  }, [hasFields, model]);
  return (
    <form
      ref={box}
      className="content-page form"
      aria-label={node.title ?? model.title}
      tabIndex={hasFields ? undefined : 0}
      noValidate
      onSubmit={(event) => event.preventDefault()}
    >
      {parts.map((part) => {
        if (isField(part)) {
          return <FormField key={part.id} node={part} leaves={leaves.has(part.name)} />;
        }
        if (part.kind === "list") {
          return (
            <div key={part.id} className="form-items">
              <ListItems ref={items} node={part} narrow onRun={onRun} />
            </div>
          );
        }
        if (part.kind === "grid") {
          return (
            <div key={part.id} className="form-items">
              <GridItems ref={items} node={part} onRun={onRun} />
            </div>
          );
        }
        return <Part key={part.id} node={part} />;
      })}
    </form>
  );
}

function CollectionPage({
  node,
  items,
  onRun,
  footed,
}: {
  node: Collection;
  items: Ref<ItemsHandle>;
  onRun: () => void;
  footed: boolean;
}) {
  const { model } = useView();
  const text = model.text(node);
  const box = useRef<HTMLDivElement>(null);
  const isEmpty = model.groups(node).length === 0;
  const focusable = node.search == null;
  useLayoutEffect(() => {
    if (focusable) box.current?.querySelector<HTMLElement>("[role='listbox']")?.focus();
  }, [focusable, isEmpty]);
  if (isEmpty) {
    if (model.state.state === "failed") return null;
    const isWaiting =
      model.state.state === "loading" ||
      (model.state.state === "partial" && model.state.still_working) ||
      !model.isAnswered(node);
    if (isWaiting) {
      return node.kind === "grid" ? (
        <div className="cells">
          <Skeleton
            shape="grid"
            count={node.layout.columns * 2}
            columns={node.layout.columns}
            cell={node.layout.shape}
          />
        </div>
      ) : (
        <Skeleton shape="rows" />
      );
    }
    const empty = childOf(model.nodes, node, "empty");
    return (
      <EmptyState
        title={empty?.title ?? (text ? `Nothing matches ${text}` : "There is nothing here yet")}
        picture={empty?.picture && <PictureView large picture={empty.picture} />}
      >
        {empty?.text}
      </EmptyState>
    );
  }
  if (node.kind === "grid") {
    return <GridItems ref={items} node={node} focusable={focusable} onRun={onRun} />;
  }
  if (!node.shows_detail) {
    return (
      <div ref={box} className="content">
        <ListItems ref={items} node={node} focusable={focusable} onRun={onRun} />
      </div>
    );
  }
  const item = model.selectedItem(node);
  const detail = childOf(model.nodes, item, "detail");
  return (
    <div ref={box} className="split" data-footed={footed || undefined}>
      <div className="split-items">
        <ListItems ref={items} node={node} narrow focusable={focusable} onRun={onRun} />
      </div>
      <div className="split-detail" tabIndex={0} role="region" aria-label={item?.title ?? "Detail"}>
        {detail ? (
          <DetailPage key={item?.key} node={detail} pane />
        ) : (
          <p className="quiet">{item ? "This has no more to show." : "Nothing is selected."}</p>
        )}
      </div>
    </div>
  );
}

/** What is missing, where the last row does not say it already. */
function StateLine({
  isListed,
  hasContent,
  onRetry,
  onLeave,
  onAskPermission,
}: {
  isListed: boolean;
  hasContent: boolean;
  onRetry: (() => void) | undefined;
  onLeave: () => void;
  onAskPermission: ViewPageProps["onAskPermission"];
}) {
  const { model } = useView();
  const surroundings = useSurroundings();
  const { state } = model;
  if (state.state === "failed") {
    const Failed = hasContent ? FailedLine : FailedState;
    return (
      <Failed
        problem={state.problem}
        onRetry={onRetry}
        onLeave={onLeave}
        onAskPermission={onAskPermission}
      />
    );
  }
  const status = statusOf(state);
  // Gray shapes say it to everyone who can see them.
  const hasShapes = !hasContent || (model.page?.kind === "detail" && model.page.loading);
  if (state.state === "loading" && hasShapes) {
    return (
      <p className="unseen" role="status">
        Loading
      </p>
    );
  }
  if (!status || isListed) return null;
  return (
    <div className="state-line" role="status">
      <Notice tone={status.tone === "warning" ? "warning" : "plain"}>
        {status.words(surroundings)}
      </Notice>
    </div>
  );
}
