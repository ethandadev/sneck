import type { Problem } from "@sneck/contracts";
import { describe, expect, test } from "vitest";
import { explain } from "./problem";
import type { Surroundings } from "./system";

const mac: Surroundings = { system: "macos", version: [26, 5] };
const words = (problem: Problem) => explain(problem, mac);

describe("the words for a problem", () => {
  test("an error always has a title, also when its owner sent none", () => {
    expect(words({ code: "failed", message: " ", may_have_happened: false }).title).toBe(
      "This did not work",
    );
    const lost: Problem = { code: "network", host: "tickets.example", message: "", sent: true };
    expect(words(lost)).toMatchObject({
      title: "This did not work",
      detail: "The request had already left for tickets.example.",
    });
  });

  test("what may have happened already is not offered again", () => {
    for (const may_have_happened of [true, false]) {
      expect(words({ code: "timed-out", may_have_happened }).mayRetry).toBe(!may_have_happened);
      expect(words({ code: "failed", message: "No", may_have_happened }).mayRetry).toBe(
        !may_have_happened,
      );
    }
  });
});
