import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { tokens } from "@sneck/contracts";
import { describe, expect, test } from "vitest";
import { ROW_HEIGHT } from "../kit/Rows";
import { declarationsOf, leaveTwins, problemsOf, scriptProblemsOf } from "./check";
import { contrast } from "./contrast";

const root = join(import.meta.dirname, "..");
const files = readdirSync(root, { recursive: true, encoding: "utf8" }).map((name) =>
  name.replaceAll("\\", "/"),
);
const read = (name: string) => readFileSync(join(root, name), "utf8");
const tokenFile = read("style/tokens.css");
const values = new Map(declarationsOf(tokenFile).map(({ property, value }) => [property, value]));
/** The value of a color in one theme. */
function color(name: string, theme: "light" | "dark"): string {
  const parts = /^light-dark\((#\w{6}), (#\w{6})\)$/.exec(values.get(`--sneck-${name}`) ?? "");
  const found = parts?.[theme === "light" ? 1 : 2];
  if (!found) throw new Error(`${name} is no color`);
  return found;
}

test("every token of the contracts has a value", () => {
  const names = JSON.stringify(tokens).match(/--sneck-[a-z0-9-]+/g) ?? [];
  expect(names.length).toBeGreaterThan(60);
  expect(names.filter((name) => !values.has(name))).toEqual([]);
});

test("every used token exists and every own one is used", () => {
  const all = files.filter((name) => /\.(css|tsx?)$/.test(name) && !name.includes(".test."));
  const text = all.map(read).join("\n");
  const used = [...text.matchAll(/(?:var\(|")(--sneck-[a-z0-9-]*[a-z0-9])["),]/g)];
  expect(used.map(([, name = ""]) => name).filter((name) => !values.has(name))).toEqual([]);
  const shared = JSON.stringify(tokens);
  const own = [...values.keys()].filter((name) => !shared.includes(`"${name}"`));
  const unused = own.filter((name) => (text.match(new RegExp(`${name}\\b`, "g")) ?? []).length < 2);
  // The names of the hues are put together from what an extension asks for, and
  // every size of the scale has its line height.
  expect(unused.filter((name) => !/-hue-|^--sneck-size-/.test(name))).toEqual([]);
});

test("no other token has a leave color", () => {
  expect(leaveTwins(values)).toEqual([]);
});

test("the row height in the script is the one in the style", () => {
  expect(values.get("--sneck-window-row")).toBe(`${ROW_HEIGHT}px`);
});

describe("style sheets", () => {
  const sheets = files.filter((name) => name.endsWith(".css") && !name.startsWith("style/"));
  test.each([...sheets, "style/base.css"])("%s uses only tokens", (name) => {
    expect(problemsOf(read(name), { mayLeave: name === "kit/leave.css" })).toEqual([]);
  });

  test("every sheet of a folder is part of the interface", () => {
    for (const name of sheets.filter((one) => !one.endsWith("index.css"))) {
      const folder = name.slice(0, name.lastIndexOf("/"));
      expect(read(`${folder}/index.css`)).toContain(`"./${name.slice(folder.length + 1)}"`);
    }
  });
});

test.each(files.filter((name) => /\.tsx?$/.test(name) && !name.includes(".test.")))(
  "%s has no colors and sizes of its own",
  (name) => {
    // The samples stand for pictures and links from somewhere else.
    if (name === "style/check.ts" || name.startsWith("fake/")) return;
    expect(scriptProblemsOf(read(name), name === "kit/Leave.tsx")).toEqual([]);
  },
);

describe("the check itself", () => {
  test.each([
    ["a color", ".a { color: #123456; }"],
    ["a named color", ".a { color: white; }"],
    ["a mixed color", ".a { color: color-mix(in srgb, var(--sneck-text), var(--sneck-ink)); }"],
    ["a length", ".a { margin: 5px; }"],
    ["a length in a calculation", ".a { margin: calc(var(--sneck-space-1) + 2px); }"],
    ["a length as a fallback", ".a { margin: var(--sneck-space-1, 3px); }"],
    ["a share", ".a { width: 73%; }"],
    ["a time", ".a { transition: opacity 80ms; }"],
    ["a layer", ".a { z-index: 5; }"],
    ["a weight", ".a { font-weight: 500; }"],
    ["a moving size", ".a { transition: width var(--sneck-motion-step); }"],
    ["a moving size on its own", ".a { transition-property: opacity, height; }"],
    ["a moving color", ".a { transition: background var(--sneck-motion-step); }"],
    ["a size in an animation", "@keyframes a { to { width: var(--sneck-space-1); } }"],
    ["a gradient", ".a { background: linear-gradient(var(--sneck-ink), var(--sneck-text)); }"],
    ["a new token", ".a { --sneck-mine: 4; }"],
    ["a nested rule", ".a { .b { margin: 5px; } }"],
    ["a rule for a width", "@media (width > 40rem) { .a { margin: 5px; } }"],
    ["the last declaration", ".a { color: var(--sneck-text); margin: 5px }"],
    ["the leave color", ".a { color: var(--sneck-leave); }"],
    ["the leave mark", ".leave-mark { background: var(--sneck-leave-mark); }"],
  ])("finds %s", (_, css) => {
    expect(problemsOf(css, { mayLeave: false })).toHaveLength(1);
  });

  test("finds the leave color on a class that does not leave", () => {
    expect(problemsOf(".a { color: var(--sneck-leave); }", { mayLeave: true })).toHaveLength(1);
    expect(problemsOf(".leave-a { color: var(--sneck-leave); }", { mayLeave: true })).toEqual([]);
  });

  test("finds a token that has a leave color under another name", () => {
    const leave = ["--sneck-leave", "light-dark(#065d6d, #84dbe5)"] as const;
    const twins = (value: string) => leaveTwins(new Map([leave, ["--sneck-other", value]]));
    expect(twins("light-dark(#123456, #84DBE5)")).toEqual(["--sneck-other"]);
    expect(twins("var(--sneck-leave)")).toEqual(["--sneck-other"]);
    expect(twins("light-dark(#123456, #654321)")).toEqual([]);
  });

  test("finds a size and a time in a script", () => {
    for (const source of [
      "<b style={{ width: 73 }} />",
      '<b style={{ marginTop: "5rem" }} />',
      'box.style.top = "12px";',
      'copy.style.transition = "opacity 80ms";',
    ]) {
      expect(scriptProblemsOf(source, false), source).toEqual(["a size or time in a script"]);
    }
    for (const source of ['style={{ "--at": place }}', "box.style.left = `${left}px`;"]) {
      expect(scriptProblemsOf(source, false), source).toEqual([]);
    }
  });

  test("finds a color and a leave class in a script", () => {
    expect(scriptProblemsOf('const a = "#123456";', false)).toHaveLength(1);
    expect(scriptProblemsOf('<b className="leave-arrow" />', false)).toHaveLength(1);
    expect(scriptProblemsOf('style.color = "var(--sneck-leave)"', false)).toHaveLength(1);
  });
});

describe.each(["light", "dark"] as const)("contrast in %s", (theme) => {
  const text: [string, string][] = [
    ["text", "ground-inside"],
    ["text", "ground-hover"],
    ["text", "ground-menu"],
    ["text", "ground-outside"],
    ["text", "danger-hold"],
    ["text", "danger-soft"],
    ["text", "leave-mark"],
    ["text-secondary", "ground-inside"],
    ["text-secondary", "ground-hover"],
    ["text-secondary", "ground-menu"],
    ["text-outside", "ground-outside"],
    ["text-on-ink", "ink"],
    ["text-on-ink", "ink-hover"],
    ["text-on-ink", "ink-pressed"],
    ["text-on-ink", "leave"],
    ["text-on-ink", "leave-hover"],
    ["text-on-ink", "leave-pressed"],
    ["leave", "ground-inside"],
    ["leave", "ground-menu"],
    ["leave", "ground-outside"],
    ["danger", "ground-inside"],
    ["danger", "ground-menu"],
    ["danger", "danger-soft"],
    ["warning", "ground-inside"],
    ["warning", "warning-soft"],
    ["success", "ground-inside"],
    ["success", "success-soft"],
    ...["red", "orange", "yellow", "green", "blue", "purple", "magenta"].flatMap(
      (hue): [string, string][] => [
        [`hue-${hue}`, "ground-inside"],
        [`hue-${hue}`, "ground-hover"],
      ],
    ),
  ];
  test.each(text)("%s can be read on %s", (front, back) => {
    expect(contrast(color(front, theme), color(back, theme))).toBeGreaterThanOrEqual(4.5);
  });

  const shapes: [string, string][] = [
    ["line", "ground-inside"],
    ["line", "ground-outside"],
    ["focus", "ground-inside"],
    ["focus", "ground-hover"],
    ["focus", "ground-outside"],
    ["border-control", "ground-inside"],
    ["border-control", "ground-hover"],
    ["ink", "ground-inside"],
    ["leave", "ground-outside"],
    ["leave", "leave-mark"],
    ["danger", "danger-hold"],
  ];
  test.each(shapes)("%s can be seen on %s", (front, back) => {
    expect(contrast(color(front, theme), color(back, theme))).toBeGreaterThanOrEqual(3);
  });
});
