import type { AllSettings, Json, Settings } from "@sneck/contracts";
import { describe, expect, test } from "vitest";
import { FakeCore, Refusal } from "../fake/core";
import { SettingsModel } from "./settings";

async function loaded() {
  const core = new FakeCore("settings-window");
  const saved: Record<string, Json> = { "look.theme": "system", "clipboard.keep": true };
  const all = (): AllSettings => ({ values: { ...saved } as Settings, problems: {} });
  const waiting: { key: string; value: Json; save: () => void; refuse: () => void }[] = [];
  core.on("settings.read", all);
  core.on(
    "settings.change",
    ({ key, value }) =>
      new Promise((answer, reject) =>
        waiting.push({
          key,
          value,
          save: () => {
            saved[key] = value;
            answer(all());
          },
          refuse: () => reject(new Refusal({ code: "storage", reason: { why: "disk-full" } })),
        }),
      ),
  );
  const model = new SettingsModel(core);
  await model.load();
  const settle = () => new Promise((done) => setTimeout(done, 5));
  return { model, waiting, settle };
}

describe("the settings", () => {
  test("shows a change at once and keeps it when it was saved", async () => {
    const { model, waiting, settle } = await loaded();
    void model.change("look.theme", "dark");
    expect(model.values["look.theme"]).toBe("dark");
    expect(model.saving.has("look.theme")).toBe(true);
    await settle();
    waiting[0]?.save();
    await settle();
    expect(model.values["look.theme"]).toBe("dark");
    expect(model.saving.has("look.theme")).toBe(false);
  });

  test("brings back what is saved when a change fails, and can try again", async () => {
    const { model, waiting, settle } = await loaded();
    void model.change("look.theme", "dark");
    await settle();
    waiting[0]?.refuse();
    await settle();
    expect(model.values["look.theme"]).toBe("system");
    expect(model.failed.get("look.theme")?.problem.code).toBe("storage");
    model.failed.get("look.theme")?.retry();
    await settle();
    expect(waiting[1]).toMatchObject({ key: "look.theme", value: "dark" });
    expect(model.failed.has("look.theme")).toBe(false);
  });

  test("the answer to an older change does not undo a newer one", async () => {
    const { model, waiting, settle } = await loaded();
    void model.change("look.theme", "dark");
    void model.change("look.theme", "light");
    void model.change("clipboard.keep", false);
    await settle();
    waiting[0]?.save();
    await settle();
    expect(model.values["look.theme"]).toBe("light");
    expect(model.values["clipboard.keep"]).toBe(false);
    expect(model.saving.has("look.theme")).toBe(true);
  });

  test("a newer change that fails falls back to what was really saved", async () => {
    const { model, waiting, settle } = await loaded();
    void model.change("look.theme", "dark");
    void model.change("look.theme", "light");
    await settle();
    waiting[0]?.refuse();
    waiting[1]?.refuse();
    await settle();
    expect(model.values["look.theme"]).toBe("system");
  });
});
