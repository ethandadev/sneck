import type { EventValue, HandlerId, Node, ViewChange, ViewOpened } from "@sneck/contracts";
import { describe, expect, test } from "vitest";
import { draft, type Draft } from "../fake/views";
import { isSettled, panelOf, SETTLE_MS, ViewModel } from "./model";
import { type Collection, type FieldNode, panelLines } from "./tree";

const owner = { kind: "extension", key: "sample", name: "Sample" } as never;

function opened(pages: Draft[], kept: ViewOpened["kept"] = null) {
  let generation = 0;
  let revision = 0;
  let id = 0;
  const clock = { now: 10_000 };
  const used: { handler: HandlerId; value: EventValue }[] = [];
  const model = new ViewModel(
    { view: "v", title: "Sample", owner, kept },
    {
      nextGeneration: () => (generation += 1),
      generation: () => generation,
      use: (_, handler, value) => used.push({ handler, value }),
      now: () => clock.now,
    },
  );
  const put = ({ kind, props, children }: Draft, changes: ViewChange[]): number => {
    id += 1;
    const own = id;
    const ids = children.map((child) => put(child, changes));
    changes.push({ change: "put", node: { ...props, kind, id: own, children: ids } as Node });
    return own;
  };
  /** Sends the pages again, as the answer to the event with this number. */
  const send = (next: Draft[], seen = generation) => {
    const changes: ViewChange[] = [];
    id = 0;
    const ids = next.map((page) => put(page, changes));
    changes.push({ change: "roots", ids }, { change: "state", state: { state: "ready" } });
    return apply(changes, seen);
  };
  const apply = (changes: ViewChange[], seen = generation) => {
    const update = { view: "v", revision: revision + 1, generation: seen, changes };
    const isDrawn = model.apply({ update, effects: {} });
    if (isDrawn) revision += 1;
    return isDrawn;
  };
  send(pages, 0);
  return { model, used, clock, send, apply, list: () => model.page as Collection };
}

const items = (...keys: string[]) =>
  keys.map((key) => draft("list-item", { key, title: key } as never));
const list = (keys: string[], props: object = {}) => draft("list", props as never, items(...keys));
const typed = (on_change: string | null = null, filter = "window") => ({
  search: { filter, text: null, placeholder: null, on_change, throttle: false },
});

describe("the items of a view", () => {
  test("starts with the first item, or with the one from last time", () => {
    const fresh = opened([list(["a", "b"])]);
    expect(fresh.model.selected(fresh.list())).toBe("a");
    const again = opened([list(["a", "b"])], { view: "v", search: null, selected: "b", fields: {} });
    expect(again.model.selected(again.list())).toBe("b");
  });

  test("late items never move what the person selected", () => {
    const { model, send, list: page } = opened([list(["a", "b"])]);
    model.select(page(), "b");
    send([list(["new", "a", "other", "b"])]);
    expect(model.selected(page())).toBe("b");
  });

  test("a chosen item that is gone leaves nothing, so Enter cannot hit its neighbor", () => {
    const { model, send, list: page } = opened([list(["a", "b"])]);
    model.select(page(), "b");
    send([list(["a", "c"])]);
    expect(model.selected(page())).toBeUndefined();
    expect(model.selectedItem(page())).toBeUndefined();
  });

  test("Enter waits for the answer to the last typing and a moment longer", () => {
    const start = list(["a", "b"], typed("search", "owner"));
    const { model, clock, send, list: page } = opened([start]);
    model.type(page(), "b");
    expect(model.isAnswered(page())).toBe(false);
    expect(model.isSettled(page())).toBe(false);
    send([list(["b", "bb"], typed("search", "owner"))]);
    expect(model.selected(page())).toBe("b");
    expect(model.isAnswered(page())).toBe(true);
    expect(model.isSettled(page())).toBe(false);
    clock.now += SETTLE_MS;
    expect(model.isSettled(page())).toBe(true);
  });

  test("an answer to older typing changes neither the text nor the selection rule", () => {
    const start = list(["a"], typed("search", "owner"));
    const { model, send, list: page } = opened([start]);
    model.type(page(), "x");
    const seen = model.generation();
    model.type(page(), "xy");
    const older = { search: { ...typed("search", "owner").search, text: "x" } };
    send([list(["late"], older)], seen);
    expect(model.text(page())).toBe("xy");
    expect(model.isAnswered(page())).toBe(false);
  });

  test("filters by itself and selects the best match", () => {
    const { model, list: page } = opened([list(["Kitchen", "Hall", "Front hall"], typed())]);
    model.type(page(), "hall");
    const shown = model.groups(page()).flatMap((group) => group.items.map((item) => item.key));
    expect(shown).toEqual(["Hall", "Front hall"]);
    expect(model.selected(page())).toBe("Hall");
  });

  test.each([
    [true, ["Hall"]],
    [false, ["Kitchen", "Hall"]],
  ])("a menu that filters: %s", (filters, titles) => {
    const action = (title: string) => draft("panel-action", { title, on_run: title } as never);
    const menu = draft("panel-menu", { title: "Rooms", filters } as never, [
      action("Kitchen"),
      action("Hall"),
    ]);
    const { model } = opened([draft("list", {}, [draft("action-panel", {}, [menu])])]);
    const parent = [...model.nodes.values()].find((node) => node.kind === "panel-menu");
    const found = panelLines(model.nodes, parent, "hall");
    expect(found.map((line) => line.kind === "entry" && line.node.title)).toEqual(titles);
  });

  test("Enter uses the actions of the selected item before those of the page", () => {
    const panel = (title: string) => draft("action-panel", { title } as never);
    const { model } = opened([
      draft("list", {}, [
        panel("page"),
        draft("list-item", { key: "a", title: "a" } as never, [panel("item")]),
        draft("list-item", { key: "b", title: "b" } as never),
      ]),
    ]);
    expect(panelOf(model)?.title).toBe("item");
    model.select(model.page as Collection, "b");
    expect(panelOf(model)?.title).toBe("page");
  });
});

test("no key runs anything right after a chosen item is gone, also in a form", () => {
  const form = (...keys: string[]) => draft("form", {}, [draft("list", {}, items(...keys))]);
  const { model, clock, send } = opened([form("a", "b")]);
  model.select(model.nodes.get(model.page?.children[0] as number) as Collection, "b");
  expect(isSettled(model)).toBe(true);
  send([form("a")]);
  expect(isSettled(model)).toBe(false);
  clock.now += SETTLE_MS;
  expect(isSettled(model)).toBe(true);
});

describe("the fields of a view", () => {
  const name = (props: object = {}) => draft("text-field", { name: "place", ...props } as never);
  const field = (model: ViewModel) => {
    const page = model.page as Node;
    return [page.id, model.nodes.get(page.children[0] as number) as FieldNode] as const;
  };

  test("a value of the owner that is older than the typing does not win", () => {
    const { model, send } = opened([draft("form", {}, [name({ value: "a", on_change: "h" })])]);
    model.setField(...field(model), "ab");
    const seen = model.generation();
    model.setField(...field(model), "abc");
    send([draft("form", {}, [name({ value: "AB", on_change: "h" })])], seen);
    expect(model.field(...field(model))).toBe("abc");
    send([draft("form", {}, [name({ value: "ABC", on_change: "h" })])]);
    expect(model.field(...field(model))).toBe("ABC");
  });

  test("keeps what is typed when a field appears above it", () => {
    const { model, send } = opened([draft("form", {}, [name()])]);
    model.setField(...field(model), "typed");
    send([draft("form", {}, [draft("text-field", { name: "first" } as never), name()])]);
    expect(model.formValues((model.page as Node).id)).toEqual({ first: "", place: "typed" });
  });

  test("says what is wrong only after the field was left or the form was run", () => {
    const { model } = opened([draft("form", {}, [name()])]);
    const [root, node] = field(model);
    model.setFieldProblem(root, node, "Half a date");
    expect(model.fieldProblem(root, node)).toBeUndefined();
    model.leaveField(root, node);
    expect(model.fieldProblem(root, node)).toBe("Half a date");
    model.setFieldProblem(root, node, "Another one");
    expect(model.fieldProblem(root, node)).toBe("Another one");
    model.setFieldProblem(root, node, undefined);
    expect(model.checkForm(root)).toBe(true);
    model.setFieldProblem(root, node, "Half a date");
    expect(model.fieldProblem(root, node)).toBeUndefined();
    expect(model.checkForm(root)).toBe(false);
    expect(model.fieldProblem(root, node)).toBe("Half a date");
    expect(model.focus?.id).toBe(node.id);
  });

  test("a reset wins over everything that was typed and over the value from last time", () => {
    const fields = { place: { value: "last time", is_date: false } };
    const kept = { view: "v", search: null, selected: null, fields };
    const start = [draft("form", { on_change: "all" }, [name({ default: "Hall", on_change: "h" })])];
    const { model, used, apply } = opened(start, kept);
    const [root, node] = field(model);
    expect(model.field(root, node)).toBe("last time");
    const seen = model.generation();
    model.setField(root, node, "typed");
    model.setFieldProblem(root, node, "Half a date");
    model.leaveField(root, node);
    used.length = 0;
    // The owner had not seen the typing yet.
    expect(apply([{ change: "reset", id: node.id }], seen)).toBe(true);
    expect(model.field(root, node)).toBe("Hall");
    expect(model.fieldProblem(root, node)).toBeUndefined();
    expect(model.checkForm(root)).toBe(true);
    expect(model.resetsOf(root, node)).toBe(1);
    expect(used).toEqual([
      { handler: "h", value: { kind: "value", value: "Hall" } },
      { handler: "all", value: { kind: "form", values: { place: "Hall" } } },
    ]);
    used.length = 0;
    apply([{ change: "reset", id: node.id }]);
    expect(model.resetsOf(root, node)).toBe(2);
    expect(used).toEqual([]);
  });

  test("a reset happens after all other changes and shows the value of the owner first", () => {
    const { model, apply } = opened([draft("form", {}, [name({ default: "Hall" })])]);
    const [root, node] = field(model);
    model.setField(root, node, "typed");
    const changes: ViewChange[] = [
      { change: "reset", id: node.id },
      { change: "put", node: { ...node, value: "Door" } as Node },
    ];
    expect(apply(changes, 0)).toBe(true);
    expect(model.field(...field(model))).toBe("Door");
  });

  test("only a field can start over", () => {
    const { model, apply } = opened([draft("form", {}, [name()])]);
    expect(apply([{ change: "reset", id: (model.page as Node).id }])).toBe(false);
    expect(apply([{ change: "reset", id: 42 }])).toBe(false);
  });

  test("tells the owner what a field holds when the keyboard comes and goes", () => {
    const { model, used } = opened([
      draft("form", {}, [name({ default: "Hall", on_focus: "in", on_leave: "out" })]),
    ]);
    model.enterField(...field(model));
    model.leaveField(...field(model));
    const value = { kind: "value", value: "Hall" };
    expect(used).toEqual([
      { handler: "in", value },
      { handler: "out", value },
    ]);
  });

  test("never gives back what is in a secret field", () => {
    const { model } = opened([
      draft("form", {}, [name(), draft("text-field", { name: "word", secret: true } as never)]),
    ]);
    expect(Object.keys(model.kept().fields)).toEqual(["place"]);
  });

  test("a dropdown never holds a choice that it does not offer", () => {
    const choice = (value: string) => draft("dropdown-item", { value, title: value } as never);
    const { model, send } = opened([
      draft("form", {}, [draft("dropdown", { name: "room" } as never, [choice("a"), choice("b")])]),
    ]);
    model.setField(...field(model), "b");
    send([draft("form", {}, [draft("dropdown", { name: "room" } as never, [choice("c")])])]);
    expect(model.field(...field(model))).toBe("c");
  });

  test("does not send a form with a mistake in it", () => {
    const { model } = opened([draft("form", {}, [name()])]);
    const [root, node] = field(model);
    model.setFieldProblem(root, node, "Type a date such as 2026-12-23");
    expect(model.checkForm(root)).toBe(false);
    expect(model.focus?.id).toBe(node.id);
    model.setFieldProblem(root, node, undefined);
    expect(model.checkForm(root)).toBe(true);
  });
});

describe("an update of a view", () => {
  test("changes nothing if a part is missing", () => {
    const { model, apply } = opened([list(["a"])]);
    const { nodes, roots } = model;
    expect(apply([{ change: "children", id: 99, children: [] }])).toBe(false);
    expect(apply([{ change: "roots", ids: [42] }])).toBe(false);
    expect(model.nodes).toBe(nodes);
    expect(model.roots).toBe(roots);
  });

  test("refuses a tree that leads back into itself", () => {
    const { model, apply } = opened([list(["a"])]);
    const page = model.page as Node;
    expect(apply([{ change: "children", id: page.id, children: [page.id] }])).toBe(false);
    const child = page.children[0] as number;
    expect(apply([{ change: "children", id: page.id, children: [child, child] }])).toBe(false);
  });
});
