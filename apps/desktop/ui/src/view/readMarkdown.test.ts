import { describe, expect, test } from "vitest";
import { inlineOf, readMarkdown } from "./readMarkdown";

const kinds = (source: string) => readMarkdown(source).map(({ kind }) => kind);

describe("markdown", () => {
  test("reads the usual blocks", () => {
    expect(
      kinds("# One\n\nWords\n\n- a\n- b\n\n> said\n\n```js\nlet a\n```\n\n---\n\n| a |\n|---|\n| b |"),
    ).toEqual(["heading", "paragraph", "list", "quote", "code", "rule", "table"]);
  });

  test("markup of a page stays text", () => {
    const text = `<img src=x onerror="alert(1)"> <script>alert(1)</script>`;
    expect(readMarkdown(text)).toEqual([
      { kind: "paragraph", inline: [{ kind: "text", text }] },
    ]);
  });

  test("keeps what is in code as it is", () => {
    expect(readMarkdown("```\n# no heading\n**not bold**\n```")).toMatchObject([
      { kind: "code", text: "# no heading\n**not bold**" },
    ]);
    expect(inlineOf("`**a**`")).toEqual([{ kind: "code", text: "**a**" }]);
  });

  test("reads links, pictures and marks inside of each other", () => {
    expect(inlineOf("**[a](https://b.example)**")).toEqual([
      {
        kind: "strong",
        inline: [{ kind: "link", url: "https://b.example", inline: [{ kind: "text", text: "a" }] }],
      },
    ]);
    expect(inlineOf("![a cat](https://b.example/c.png)")).toEqual([
      { kind: "image", url: "https://b.example/c.png", words: "a cat" },
    ]);
  });

  test("a heading may end with marks, but not every mark ends it", () => {
    const words = (source: string) => {
      const [block] = readMarkdown(source);
      return block?.kind === "heading" && block.inline.map((one) => "text" in one && one.text).join("");
    };
    expect(["# One ##", "# C#", "#", "# #", "### One  "].map(words)).toEqual(["One", "C#", "", "", "One"]);
  });

  test("brackets that lead nowhere stay as they are", () => {
    expect(inlineOf("[a [b](https://c.example)")).toEqual([
      { kind: "text", text: "[a " },
      { kind: "link", url: "https://c.example", inline: [{ kind: "text", text: "b" }] },
    ]);
    expect(inlineOf("[a] (b)")).toEqual([{ kind: "text", text: "[a] (b)" }]);
  });

  test("a line ends where its text says so", () => {
    expect(inlineOf("a  \nb\\\nc\nd")).toEqual([
      { kind: "text", text: "a" },
      { kind: "break" },
      { kind: "text", text: "b" },
      { kind: "break" },
      { kind: "text", text: "c d" },
    ]);
  });

  test("a list of tasks knows what is done", () => {
    expect(readMarkdown("- [x] a\n- [ ] b")).toMatchObject([
      { kind: "list", items: [{ done: true }, { done: false }] },
    ]);
  });

  test("text that is made to be slow or deep is read quickly", { timeout: 60_000 }, () => {
    const hostile = [
      "*".repeat(20_000),
      "[".repeat(20_000),
      "![".repeat(10_000),
      "`".repeat(20_001),
      "> ".repeat(5_000),
      `${"*a **b ".repeat(4_000)}`,
      Array.from({ length: 2_000 }, (_, depth) => `${"  ".repeat(depth % 40)}- a`).join("\n"),
      `|${"-|".repeat(10_000)}`,
      `${"_".repeat(9_999)} ${"<".repeat(9_999)}`,
      "[](".repeat(7_000),
      `[](${" ".repeat(20_000)}`,
      `# a${" ".repeat(20_000)}b`,
      `# ${"# ".repeat(10_000)}b`,
      `a${" ".repeat(20_000)}b\nc`,
      `http://a${".".repeat(20_000)}b`,
      "http://a. ".repeat(2_000),
      "word ".repeat(4_000),
      "line\n".repeat(4_000),
      `<${"a".repeat(20_000)}`,
      "~~~\n".repeat(5_001),
      "1. ".repeat(6_000),
      "\\".repeat(20_001),
      "&".repeat(20_000),
      "[a](b \"".repeat(3_000),
      "[a](<".repeat(4_000),
      `|a|\n|-|\n${"|".repeat(20_000)}`,
    ];
    for (const text of hostile) {
      // The time of the processor, because other programs may be busy too.
      const since = process.cpuUsage();
      readMarkdown(text);
      const passed = process.cpuUsage(since).user / 1000;
      expect(passed, text.slice(0, 12)).toBeLessThan(500);
    }
  });

  test("loses no letter of random text without marks", () => {
    const words = ["one", "two", "3", "häuser", "(x)", "a.b", "50%"];
    for (let round = 0; round < 200; round += 1) {
      const text = words.map((_, at) => words[(round * 7 + at * round) % words.length]).join(" ");
      expect(inlineOf(text)).toEqual([{ kind: "text", text }]);
    }
  });
});
