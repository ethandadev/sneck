import type { Started } from "@sneck/contracts";
import { beforeAll, describe, expect, test, vi } from "vitest";
import { FakeCore, Refusal } from "../fake/core";
import { usualRows } from "../fake/rows";
import { draft, OpenSample } from "../fake/views";
import { Launcher } from "./launcher";

beforeAll(() => {
  // jsdom has no media queries.
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener: () => {} }));
});

const [first, second] = usualRows as [(typeof usualRows)[0], (typeof usualRows)[0]];
const settle = () => new Promise((done) => setTimeout(done, 10));
const extension = { kind: "extension", key: "sample", name: "Sample" } as never;

async function running() {
  const core = new FakeCore("main-window");
  core.on("search.query", ({ generation, text }) => ({
    generation,
    revision: 1,
    rows: text === "" ? usualRows : [{ ...first, key: "found", title: text }],
    waiting_for: [],
    failed: [],
  }));
  const launcher = new Launcher(core);
  await launcher.start();
  await settle();
  const started = () =>
    core.log
      .filter(({ method }) => method === "operation.start-item")
      .map(({ params }) => (params as { key: string }).key);
  const openView = (id: string) => {
    const view = new OpenSample(core, id, {
      title: "Sample",
      owner: extension,
      pages: [draft("detail", { markdown: "Words" })],
    });
    view.open();
    return view;
  };
  return { core, launcher, started, openView };
}

describe("the main window", () => {
  test("trying again runs the row that failed, not the one that is selected now", async () => {
    const { core, launcher, started } = await running();
    core.on("operation.start-item", () => {
      throw new Refusal({ code: "network", host: "a.example", message: "No answer", sent: false });
    });
    await launcher.run(first);
    launcher.search.select(second.key);
    launcher.note?.retry?.();
    await settle();
    expect(started()).toEqual([first.key, first.key]);
  });

  test("starts one thing at a time", async () => {
    const { core, launcher, started } = await running();
    let finish: (started: Started) => void = () => {};
    core.on("operation.start-item", () => new Promise((done) => (finish = done)));
    void launcher.run(first);
    void launcher.run(second);
    await settle();
    expect(started()).toEqual([first.key]);
    finish({ kind: "done", message: null, undo: null });
    await settle();
    expect(launcher.starting).toBeUndefined();
  });

  test("a view can be opened again only by the row that opened it", async () => {
    const { core, launcher, started, openView } = await running();
    openView("elsewhere");
    expect(launcher.view?.id).toBe("elsewhere");
    expect(launcher.reopen).toBeUndefined();
    core.on("operation.start-item", () => {
      openView("mine");
      return { kind: "opened", view: "mine" };
    });
    await launcher.run(first);
    launcher.reopen?.();
    await settle();
    expect(started()).toEqual([first.key, first.key]);
    expect(core.log.some(({ method }) => method === "view.leave")).toBe(true);
  });

  test("the message of a view stays after the view has closed", async () => {
    const { core, launcher, openView } = await running();
    const view = openView("v");
    view.toast({ style: "success", title: "Sent", message: null, actions: [] } as never);
    core.notify("view.closed", { view: "v" });
    expect(launcher.view).toBeUndefined();
    expect(launcher.looseToast?.[1].title).toBe("Sent");
    launcher.closeToast("v");
    expect(launcher.looseToast).toBeUndefined();
  });

  test("a message that the person closed does not come back, and a new one does", async () => {
    for (const isOpen of [true, false]) {
      const { core, launcher, openView } = await running();
      const view = openView("v");
      const say = (title: string) => ({ kind: "working" as const, title, buttons: [] });
      const title = () => (launcher.view?.toast ?? launcher.looseToast?.[1])?.title;
      view.toast(say("Sending"));
      if (!isOpen) core.notify("view.closed", { view: "v" });
      expect(title()).toBe("Sending");
      launcher.closeToast("v");
      await settle();
      const closed = core.log.filter(({ method }) => method === "view.toast-closed");
      expect(closed.map(({ params }) => params)).toEqual([{ view: "v", number: 1 }]);
      view.changeToast(say("Still sending"));
      expect(title()).toBeUndefined();
      view.toast(say("Another one"));
      expect(title()).toBe("Another one");
    }
  });

  test("a late change of an older message leaves the newer one alone", async () => {
    const { core, launcher, openView } = await running();
    const view = openView("v");
    view.toast({ kind: "working", title: "First", buttons: [] });
    view.toast({ kind: "success", title: "Second", buttons: [] });
    core.notify("view.toast", { view: "v", number: 1, toast: null });
    expect(launcher.view?.toast?.title).toBe("Second");
    core.notify("view.toast", { view: "v", number: 2, toast: null });
    expect(launcher.view?.toast).toBeUndefined();
  });

  test("closes a view with a missing part and says so", async () => {
    const { core, launcher, openView } = await running();
    openView("v");
    core.notify("view.changed", {
      update: { view: "v", revision: 7, generation: 0, changes: [] },
      effects: {},
    });
    await settle();
    expect(launcher.view).toBeUndefined();
    expect(launcher.note?.problem?.code).toBe("failed");
    expect(core.log.some(({ method }) => method === "view.lost")).toBe(true);
  });

  test("forgets everything when the launcher asks", async () => {
    const { core, launcher, openView } = await running();
    launcher.search.type("private words");
    await settle();
    expect(launcher.search.rows[0]?.title).toBe("private words");
    openView("v");
    const cleared = core.ask("window.clear", {});
    expect(launcher.search.rows).toEqual([]);
    await cleared;
    expect(launcher.view).toBeUndefined();
    expect(launcher.search.text).toBe("");
    expect(launcher.search.rows).toEqual(usualRows);
    expect(launcher.note).toBeUndefined();
  });

  test("a way back stays while something else starts, and closes with a message", async () => {
    const { core, launcher, openView } = await running();
    const undo = { id: "u", what: "Renamed 12 files", until: 0 };
    core.on("operation.start-item", ({ key }) =>
      key === first.key ? { kind: "done", message: "Renamed 12 files", undo } : { kind: "done" },
    );
    core.on("operation.undo", () => ({ kind: "done" }));
    await launcher.run(first);
    await launcher.run(second);
    openView("v");
    expect(launcher.note?.undo?.id).toBe("u");
    expect(launcher.undo()).toBe(true);
    await settle();
    expect(launcher.note?.undo).toBeUndefined();
    expect(launcher.note?.text).toBe("It is as it was before");
  });

  test("asks nothing before the launcher has answered", async () => {
    const core = new FakeCore("main-window");
    const launcher = new Launcher(core);
    launcher.search.type("early");
    await launcher.start();
    await settle();
    expect(core.log.map(({ method }) => method)).toEqual(["hello", "search.query"]);
    expect(core.log[1]?.params).toMatchObject({ text: "early" });
  });

  test("a call that waits for a hold keeps waiting after a short one", async () => {
    const { core, launcher } = await running();
    const prepared = { id: "p", reach: "computer", hold_ms: 1200, call: {} } as never;
    core.on("operation.start-item", () => ({ kind: "needs-confirm", prepared }));
    let reason: "held-too-short" | "expired" = "held-too-short";
    core.on("operation.confirm", () => {
      throw new Refusal({ code: "not-approved", reason });
    });
    await launcher.run(first);
    expect(launcher.asking?.prepared.id).toBe("p");
    await launcher.confirm();
    expect(launcher.asking?.problem?.code).toBe("not-approved");
    reason = "expired";
    await launcher.confirm();
    expect(launcher.asking).toBeUndefined();
    expect(launcher.note?.problem?.code).toBe("not-approved");
  });
});
