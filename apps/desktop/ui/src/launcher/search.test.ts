import type { Row, SearchQuery, SearchResults } from "@sneck/contracts";
import { describe, expect, test } from "vitest";
import { usualRows } from "../fake/rows";
import { PATIENCE_MS, SearchModel } from "./search";

function searching() {
  const asked: {
    query: SearchQuery;
    signal: AbortSignal;
    answer: (results: SearchResults) => void;
    fail: (error: unknown) => void;
  }[] = [];
  let generation = 0;
  const clock = { now: 0 };
  const model = new SearchModel({
    nextGeneration: () => (generation += 1),
    ask: (query, signal) =>
      new Promise((answer, fail) => asked.push({ query, signal, answer, fail })),
    now: () => clock.now,
  });
  return { model, asked, clock };
}

const rows = (...keys: string[]): Row[] =>
  keys.map((key) => ({ ...(usualRows[0] as Row), key, title: key, has_more: false }));
const results = (generation: number, found: Row[], revision = 1): SearchResults => ({
  generation,
  revision,
  rows: found,
  waiting_for: [],
  failed: [],
});

describe("the search", () => {
  test("selects the first row for what is typed, and nothing for an empty field", () => {
    const { model } = searching();
    model.type("");
    model.receive(results(1, rows("a", "b")));
    expect(model.selected).toBeUndefined();
    model.type("a");
    model.receive(results(2, rows("b", "a")));
    expect(model.selected).toBe("b");
  });

  test("late results never move the selection", () => {
    const { model } = searching();
    model.type("a");
    model.receive(results(1, rows("a", "b", "c")));
    model.move(1, true);
    model.receive(results(1, rows("new", "a", "other", "b"), 2));
    expect(model.selected).toBe("b");
    expect(model.place).toBe(3);
  });

  test("a selected row that is gone leaves nothing selected", () => {
    const { model } = searching();
    model.type("a");
    model.receive(results(1, rows("a", "b")));
    model.receive(results(1, rows("b", "c"), 2));
    expect(model.selected).toBeUndefined();
    expect(model.selectedRow).toBeUndefined();
  });

  test("drops results for older text and older revisions, in any order of arrival", () => {
    // A small generator with a seed, so that a failure can be repeated.
    let seed = 20261223;
    const random = (below: number) => {
      seed = (seed * 1103515245 + 12345) % 2147483648;
      return Math.floor((seed / 2147483648) * below);
    };
    for (let round = 0; round < 500; round += 1) {
      const { model } = searching();
      const late: SearchResults[] = [];
      const texts = 1 + random(4);
      for (let generation = 1; generation <= texts; generation += 1) {
        model.type("x".repeat(generation));
        for (let revision = 1; revision <= 3; revision += 1) {
          const keys = ["a", "b", "c", "d"].filter(() => random(4) > 0);
          late.push(results(generation, rows(...keys), revision));
        }
      }
      let newest = 0;
      let wanted: string | undefined;
      while (late.length > 0) {
        const [next] = late.splice(random(late.length), 1) as [SearchResults];
        const counts = next.generation === texts && next.revision > newest;
        const before = model.selected;
        const isFirst = newest === 0;
        model.receive(next);
        if (!counts) {
          expect(model.selected).toBe(before);
          continue;
        }
        newest = next.revision;
        expect(model.rows).toEqual(next.rows);
        const isThere = next.rows.some((row) => row.key === wanted);
        wanted = isFirst ? next.rows[0]?.key : isThere ? wanted : undefined;
        expect(model.selected).toBe(wanted);
        if (random(2) === 0 && next.rows.length > 0) {
          model.moveToEnd("last");
          wanted = next.rows.at(-1)?.key;
        }
      }
    }
  });

  test("cancels the question before", () => {
    const { model, asked } = searching();
    model.type("a");
    model.type("ab");
    expect(asked.map(({ signal }) => signal.aborted)).toEqual([true, false]);
  });

  test("a press before the results waits for them, but not for long", () => {
    const { model, clock } = searching();
    const ran: string[] = [];
    const press = () => model.whenCurrent(() => ran.push(model.selected ?? "nothing"));
    model.type("a");
    press();
    expect(ran).toEqual([]);
    model.receive(results(1, rows("right")));
    expect(ran).toEqual(["right"]);

    model.type("ab");
    press();
    clock.now = PATIENCE_MS + 1;
    model.receive(results(2, rows("too late")));
    expect(ran).toEqual(["right"]);
  });

  test("a press after a key that opens other rows waits for those", () => {
    const { model } = searching();
    const ran: string[] = [];
    model.type("a");
    model.whenCurrent(() => model.enter());
    model.whenCurrent(() => ran.push(model.selected ?? "nothing"));
    const [row] = rows("a") as [Row];
    model.receive(results(1, [{ ...row, has_more: true }]));
    expect(ran).toEqual([]);
    model.receive(results(2, rows("copy it")));
    expect(ran).toEqual(["copy it"]);
  });

  test("a press never runs something for text that was typed later", () => {
    const { model } = searching();
    let ran = 0;
    model.type("a");
    model.whenCurrent(() => (ran += 1));
    model.type("ab");
    model.receive(results(2, rows("b")));
    expect(ran).toBe(0);
  });

  test("a failed search says so and runs nothing", async () => {
    const { model, asked } = searching();
    let ran = 0;
    model.type("a");
    model.whenCurrent(() => (ran += 1));
    asked[0]?.fail({ code: "timed-out", may_have_happened: false });
    await Promise.resolve();
    await Promise.resolve();
    expect(model.problem?.code).toBeDefined();
    model.whenCurrent(() => (ran += 1));
    expect(ran).toBe(0);
    model.retry();
    expect(model.problem).toBeUndefined();
  });

  test("goes into a row and comes back to it", () => {
    const { model, asked } = searching();
    model.type("a");
    const [first, second] = rows("a", "b") as [Row, Row];
    model.receive(results(1, [first, { ...second, has_more: true }]));
    expect(model.enter()).toBe(false);
    model.move(1, true);
    expect(model.enter()).toBe(true);
    expect(asked.at(-1)?.query).toMatchObject({ text: "", inside: "b" });
    model.receive(results(2, rows("more")));
    expect(model.selected).toBe("more");
    expect(model.leave()).toBe(true);
    model.receive(results(3, [first, { ...second, has_more: true }]));
    expect(model.text).toBe("a");
    expect(model.selected).toBe("b");
    // Typing something else starts at the top again.
    model.type("ab");
    model.receive(results(4, rows("a", "b")));
    expect(model.selected).toBe("a");
  });

  test("forgets everything, and no late answer brings it back", () => {
    const { model } = searching();
    model.type("secret");
    model.receive(results(1, rows("secret")));
    model.clear();
    expect(model.rows).toEqual([]);
    model.receive(results(1, rows("secret"), 2));
    expect(model.rows).toEqual([]);
  });
});
