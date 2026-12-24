import { CARD_DEAF_MS, type Target } from "@sneck/contracts";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { FakeCore, Refusal } from "../fake/core";
import { makeCard } from "../fake/scenes";
import { Approval, choicesOf } from "./approval";
import { exactPieces } from "../kit/hidden";

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

async function opened() {
  const core = new FakeCore("approval-window");
  const answers: string[] = [];
  core.on("approval.answer", ({ choice }) => {
    answers.push(choice);
    return {};
  });
  const approval = new Approval(core);
  const started = approval.start();
  await vi.advanceTimersByTimeAsync(1);
  await started;
  return { core, approval, answers };
}

describe("the approval card", () => {
  test("takes no answer in the first moment", async () => {
    const { core, approval, answers } = await opened();
    const card = makeCard("usual");
    core.notify("approval.show", { card });
    approval.shown(card.id);
    await vi.advanceTimersByTimeAsync(CARD_DEAF_MS - 1);
    void approval.answer("run-and-show");
    await vi.advanceTimersByTimeAsync(1);
    expect(answers).toEqual([]);
    void approval.answer("run-and-show");
    await vi.advanceTimersByTimeAsync(1);
    expect(answers).toEqual(["run-and-show"]);
  });

  test("the time of one card does not count for the next one", async () => {
    const { core, approval, answers } = await opened();
    const first = makeCard("usual");
    core.notify("approval.show", { card: first });
    approval.shown(first.id);
    await vi.advanceTimersByTimeAsync(CARD_DEAF_MS - 100);
    const second = { ...makeCard("destroys"), id: "another" };
    core.notify("approval.show", { card: second });
    // Not on the screen yet, while the time of the first card runs out.
    await vi.advanceTimersByTimeAsync(200);
    expect(approval.isDeaf).toBe(true);
    void approval.answer("run-and-show");
    await vi.advanceTimersByTimeAsync(1);
    expect(answers).toEqual([]);
  });

  test("only one answer leaves", async () => {
    const { core, approval, answers } = await opened();
    const card = makeCard("usual");
    core.notify("approval.show", { card });
    approval.shown(card.id);
    await vi.advanceTimersByTimeAsync(CARD_DEAF_MS + 1);
    void approval.answer("skip");
    void approval.answer("run-and-send");
    await vi.advanceTimersByTimeAsync(1);
    void approval.answer("run-and-send");
    await vi.advanceTimersByTimeAsync(1);
    expect(answers).toEqual(["skip"]);
  });

  test("a card that was closed cannot be answered", async () => {
    const { core, approval, answers } = await opened();
    const card = makeCard("usual");
    core.notify("approval.show", { card });
    approval.shown(card.id);
    await vi.advanceTimersByTimeAsync(CARD_DEAF_MS + 1);
    core.notify("approval.close", { id: card.id });
    void approval.answer("run-and-show");
    await vi.advanceTimersByTimeAsync(1);
    expect(approval.isOver).toBe(true);
    expect(answers).toEqual([]);
  });

  test("says that nothing ran only when that is known", async () => {
    for (const [reply, expected] of [
      [undefined, { isTaken: true, isOver: false, problem: undefined }],
      ["held-too-short", { isTaken: false, isOver: true, problem: undefined }],
      ["expired", { isTaken: false, isOver: true, problem: { reason: "expired" } }],
    ] as const) {
      const { core, approval } = await opened();
      const card = makeCard("usual");
      let finish = () => {};
      core.on("approval.answer", () =>
        new Promise((done, fail) => {
          finish = () =>
            reply ? fail(new Refusal({ code: "not-approved", reason: reply })) : done({});
        }),
      );
      core.notify("approval.show", { card });
      approval.shown(card.id);
      await vi.advanceTimersByTimeAsync(CARD_DEAF_MS + 1);
      void approval.answer("run-and-show");
      await vi.advanceTimersByTimeAsync(1);
      core.notify("approval.close", { id: card.id });
      expect(approval.isOver).toBe(false);
      finish();
      await vi.advanceTimersByTimeAsync(1);
      expect(approval).toMatchObject(expected);
    }
  });

  test("the same card can be shown again and answered", async () => {
    const { core, approval, answers } = await opened();
    const card = makeCard("usual");
    for (const shows of [1, 2]) {
      core.notify("approval.show", { card });
      // The page is drawn anew for each of them, and so it reports each.
      expect(approval.shows).toBe(shows);
      approval.shown(card.id);
      await vi.advanceTimersByTimeAsync(CARD_DEAF_MS + 1);
    }
    void approval.answer("skip");
    await vi.advanceTimersByTimeAsync(1);
    expect(answers).toEqual(["skip"]);
  });

  test("nothing runs before the end was on the screen, and the rest works", () => {
    const off = (hasSeenAll: boolean) =>
      choicesOf(makeCard("usual"), hasSeenAll)
        .filter((choice) => choice.disabledBecause !== undefined)
        .map(({ id }) => id);
    expect(off(false)).toEqual(["run-and-show", "run-and-send"]);
    expect(off(true)).toEqual([]);
  });

  test("whatever destroys needs a hold and names what is lost", () => {
    const choices = choicesOf(makeCard("destroys"), true);
    const running = choices.filter(({ id }) => id.startsWith("run"));
    expect(running).toHaveLength(2);
    for (const choice of running) {
      expect(choice).toMatchObject({ tone: "danger", holdMs: 1200 });
      expect(choice.title).toMatch(/^Hold to empty the Trash \(214 items\)/);
    }
    expect(choices.find(({ id }) => id === "skip")?.holdMs).toBeUndefined();
  });

  // Every operation of the catalog with the level Destroy.
  const target = (kind: Target["kind"], name: string): Target => ({
    kind,
    id: name,
    name,
    facts: {},
    shown: [],
  });
  const app = (name: string) => target("app", name);
  const node = target("process", "node, 812");
  const words: [title: string, targets: Target[], hold: string][] = [
    ["Stop this process", [node], "Hold to stop this process (node, 812)"],
    ["Force it to stop", [node], "Hold to force it to stop (node, 812)"],
    ["Restart", [], "Hold to restart"],
    ["Shut down", [], "Hold to shut down"],
    ["Log out", [], "Hold to log out"],
    ["Force quit", [app("Notes")], "Hold to force quit (Notes)"],
    [
      "Quit all other apps",
      [app("Notes"), app("Mail"), app("Maps")],
      "Hold to quit all other apps (3 apps)",
    ],
    ["Restart Finder", [app("Finder")], "Hold to restart Finder"],
    ["Restart File Explorer", [app("File Explorer")], "Hold to restart File Explorer"],
  ];
  test.each(words)("%s is held with its own words", (title, targets, hold) => {
    const card = makeCard("destroys");
    const { call, question } = card;
    const other = { ...card, call: { ...call, targets }, question: { ...question, title } };
    const [run] = choicesOf(other, true);
    expect(run?.title).toBe(`${hold}, then show me the result`);
  });

  test("sending the result is marked as leaving", () => {
    const reach = (scene: string) =>
      choicesOf(makeCard(scene), true).find(({ id }) => id === "run-and-send")?.reach;
    expect(reach("usual")).toBe("outside");
  });
});

describe("a text shown exactly", () => {
  const codes = (text: string) =>
    exactPieces(text).map((piece) => (piece.kind === "code" ? `[${piece.code}]` : piece.text));

  test("shows what nobody could see otherwise", () => {
    expect(codes("ex\u200bample")).toEqual(["ex", "[U+200B]", "ample"]);
    expect(codes("a\u202egnp.exe")).toEqual(["a", "[U+202E]", "gnp.exe"]);
    expect(codes("no\u00a0break")).toEqual(["no", "[U+00A0]", "break"]);
    expect(codes("a\tb\rc")).toEqual(["a", "[U+0009]", "b", "[U+000D]", "c"]);
    expect(codes("tag\u{e0041}")).toEqual(["tag", "[U+E0041]"]);
  });

  test("leaves usual text alone", () => {
    for (const text of ["Grüße aus Köln", "日本語", "one\ntwo", "\u2764\ufe0f and \u{1f469}\u200d\u{1f4bb}"]) {
      expect(codes(text)).toEqual([text]);
    }
  });

  test("a break at the end is shown, because it cannot be seen there", () => {
    expect(codes("one\ntwo\n")).toEqual(["one\ntwo", "[U+000A]"]);
  });
});
