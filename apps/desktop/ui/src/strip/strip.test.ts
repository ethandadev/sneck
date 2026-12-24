import type { ShowStrip } from "@sneck/contracts";
import { describe, expect, test } from "vitest";
import { FakeCore, Refusal } from "../fake/core";
import { Strip } from "./strip";

const settle = () => new Promise((done) => setTimeout(done, 10));
const offer = (number: number) => ({
  view: "e1",
  number,
  buttons: [
    { title: "Show it", on_press: "show" },
    { title: "Copy its path", on_press: "copy" },
  ],
});
const undo = { id: "u1", what: "Renamed 12 files", until: Date.now() + 8000 };

async function running() {
  const core = new FakeCore("strip-window");
  const strip = new Strip(core);
  strip.start();
  await settle();
  const gone = async () => {
    await settle();
    return core.log.filter(({ method }) => method === "strip.gone").map(({ params }) => params);
  };
  const say = async (message: ShowStrip) => {
    core.notify("strip.show", message);
    await settle();
  };
  return { core, strip, gone, say };
}

describe("the strip", () => {
  test("a press takes it away and tells the command once", async () => {
    const { strip, gone, say } = await running();
    await say({ message: "Saved", offer: offer(3) });
    expect(strip.shown?.message).toBe("Saved");
    strip.end("copy");
    strip.end();
    expect(strip.shown).toBeUndefined();
    expect(await gone()).toEqual([{ view: "e1", number: 3, pressed: "copy" }]);
  });

  test("tells a command that nobody pressed anything or that another message came", async () => {
    const { strip, gone, say } = await running();
    await say({ message: "Saved", offer: offer(3) });
    await say({ message: "Saved", offer: offer(4) });
    await say({ message: "Renamed 12 files", undo });
    strip.end();
    expect(await gone()).toEqual([
      { view: "e1", number: 3, pressed: null },
      { view: "e1", number: 4, pressed: null },
    ]);
  });

  test("a message without an offer has nobody to tell", async () => {
    const { strip, gone, say } = await running();
    await say({ message: "The timer is done" });
    strip.end();
    expect(await gone()).toEqual([]);
  });

  test("the end of an undo never covers a newer message", async () => {
    const { core, strip, say } = await running();
    let finish: () => void = () => {};
    core.on("operation.undo", () => new Promise((_, reject) => {
      finish = () => reject(new Refusal({ code: "failed", message: "Open", may_have_happened: false }));
    }));
    await say({ message: "Renamed 12 files", undo });
    const undoing = strip.undo();
    void strip.undo();
    await settle();
    await say({ message: "The timer is done" });
    finish();
    await undoing;
    expect(strip.shown).toMatchObject({ message: "The timer is done" });
    expect(strip.shown?.problem).toBeUndefined();
    expect(core.log.filter(({ method }) => method === "operation.undo")).toHaveLength(1);
  });

  test("says how an undo went, and keeps the offer after a failure", async () => {
    const { core, strip, say } = await running();
    let fails = true;
    core.on("operation.undo", () => {
      if (fails) throw new Refusal({ code: "failed", message: "Open", may_have_happened: false });
      return { kind: "done", message: null, undo: null };
    });
    await say({ message: "Renamed 12 files", undo });
    await strip.undo();
    expect(strip.shown).toMatchObject({ undo, isUndoing: false, problem: { code: "failed" } });
    fails = false;
    await strip.undo();
    expect(strip.shown).toMatchObject({ message: "It is as it was before" });
    expect(strip.shown?.undo).toBeUndefined();
  });
});
