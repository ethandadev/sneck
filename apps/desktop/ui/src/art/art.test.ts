import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, test } from "vitest";

const folder = import.meta.dirname;
const icons = join(folder, "../../../src-tauri/icons");
const largest = 4096;

const color = (name: string) => `var(--sneck-${name})`;
const number = "-?(?:\\d+(?:\\.\\d+)?|\\.\\d+)";
const pattern = (source: string) => new RegExp(`^(?:${source})$`);
const plainNumber = pattern(number);
const paint = Symbol("paint");

const elements = new Set(["svg", "g", "path", "rect", "circle"]);
const attributes: Record<string, RegExp | typeof paint> = {
  xmlns: pattern("http://www\\.w3\\.org/2000/svg"),
  viewBox: pattern("0 0 \\d+ \\d+"),
  d: /^[\d\s.,MmLlHhVvCcSsQqTtAaZz-]+$/,
  transform: pattern(`(?:(?:translate|rotate|scale)\\(${number}(?:[ ,]?${number}){0,2}\\) ?)+`),
  fill: paint,
  stroke: paint,
  "fill-rule": pattern("evenodd"),
  "stroke-width": plainNumber,
  "stroke-linejoin": pattern("round"),
  "stroke-linecap": pattern("round"),
  "paint-order": pattern("stroke"),
  ...Object.fromEntries(
    ["x", "y", "width", "height", "rx", "cx", "cy", "r"].map((name) => [name, plainNumber]),
  ),
};

/** The colors a drawing may use. Leave is not among them. */
function colorsFor(file: string) {
  if (/^(menu-bar|tray)-/.test(file)) return new Set([color("text")]);
  const colors = new Set(["none", color("line"), color("border-control")]);
  if (/^(parade|glacier)\b/.test(file)) colors.add(color("ground-inside"));
  return colors;
}

/** Everything that is wrong with a drawing, in words. */
function problems(file: string, source: string) {
  const found: string[] = [];
  const bytes = new TextEncoder().encode(source).length;
  if (bytes > largest) found.push(`${bytes} bytes, more than ${largest}`);
  if (/<[!?]/.test(source)) found.push("a comment, a declaration or an entity");

  const page = new DOMParser().parseFromString(source, "image/svg+xml");
  if (page.querySelector("parsererror")) return [...found, "not well formed"];
  const root = page.documentElement;
  if (root.localName !== "svg") found.push("no svg element");
  if (!root.hasAttribute("viewBox")) found.push("no viewBox");
  if (!root.hasAttribute("fill")) found.push("no fill on the svg element, so it would be black");
  if (root.hasAttribute("width") || root.hasAttribute("height")) found.push("a fixed size");
  if (root.textContent?.trim()) found.push("text");

  const colors = colorsFor(file);
  for (const element of [root, ...root.querySelectorAll("*")]) {
    if (!elements.has(element.localName)) found.push(`element ${element.localName}`);
    for (const { name, value } of element.attributes) {
      const rule = Object.hasOwn(attributes, name) ? attributes[name] : undefined;
      if (rule === undefined) found.push(`attribute ${name}`);
      else if (rule === paint ? !colors.has(value) : !rule.test(value)) {
        found.push(`${name} ${value}`);
      }
    }
  }
  return found;
}

/** Turns coin-{heads,tails}.svg and plant-{00..10}.svg into single names. */
function expand(name: string): string[] {
  const braces = /\{([^{}]+)\}/.exec(name);
  const inside = braces?.[1];
  if (!braces || !inside) return [name];
  const range = /^(\d+)\.\.(\d+)$/.exec(inside);
  const from = Number(range?.[1]);
  const choices = range
    ? Array.from({ length: Number(range[2]) - from + 1 }, (_, step) =>
        String(from + step).padStart(range[1]?.length ?? 0, "0"),
      )
    : inside.split(",");
  return choices.flatMap((choice) => expand(name.replace(braces[0], choice)));
}

const files = readdirSync(folder).filter((file) => file.endsWith(".svg"));
const read = (file: string) => readFileSync(join(folder, file), "utf8");
const listed = new Map(
  [...readFileSync(join(folder, "README.md"), "utf8").matchAll(/^\| `([^`]+)` \| (\d+)x(\d+) \|/gm)]
    .flatMap(([, name = "", width, height]) =>
      expand(name).map((file) => [file, `0 0 ${width} ${height}`] as const),
    ),
);

test("the README names every drawing and nothing else", () => {
  expect([...listed.keys()].sort()).toEqual([...files].sort());
  expect(files).toHaveLength(47);
});

test.each(files)("%s keeps to the rules", (file) => {
  const source = read(file);
  expect(problems(file, source)).toEqual([]);
  expect(/viewBox="([^"]+)"/.exec(source)?.[1]).toBe(listed.get(file));
});

describe("the check refuses", () => {
  const wrap = (inside: string, more = "") =>
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9" fill="var(--sneck-line)"${more}>${inside}</svg>`;

  test("nothing in a plain drawing", () => {
    expect(problems("duck.svg", wrap('<path d="M0 0h9v9z"/>'))).toEqual([]);
  });

  test.each([
    ["a raw color", '<path fill="#1A282B" d="M0 0h9z"/>', "fill #1A282B"],
    ["a color by name", '<path stroke="red" d="M0 0h9z"/>', "stroke red"],
    ["the leave color", '<path fill="var(--sneck-leave)" d="M0 0h9z"/>', "fill var(--sneck-leave)"],
    ["the leave mark", '<path fill="var(--sneck-leave-mark)" d="M0 0h9z"/>', "fill var(--sneck-leave-mark)"],
    ["a fallback color", '<path fill="var(--sneck-line,red)" d="M0 0h9z"/>', "fill var(--sneck-line,red)"],
    ["the color of a menu bar icon", '<path fill="var(--sneck-text)" d="M0 0h9z"/>', "fill var(--sneck-text)"],
    ["an outline where none belongs", '<path stroke="var(--sneck-ground-inside)" d="M0 0h9z"/>', "stroke var(--sneck-ground-inside)"],
    ["a gradient", '<linearGradient/><path fill="url(#a)" d="M0 0h9z"/>', "fill url(#a)"],
    ["a script", "<script>go()</script>", "element script"],
    ["a script on an event", '<path onload="go()" d="M0 0h9z"/>', "attribute onload"],
    ["an embedded picture", '<image href="data:image/png;base64,AA"/>', "element image"],
    ["another page", "<foreignObject/>", "element foreignObject"],
    ["a link", '<a href="https://example.com"/>', "element a"],
    ["text", "<text>Hello</text>", "text"],
    ["a style element", "<style>path{fill:red}</style>", "element style"],
    ["a style attribute", '<path style="fill:red" d="M0 0h9z"/>', "attribute style"],
    ["see-through ink", '<path opacity=".5" d="M0 0h9z"/>', "attribute opacity"],
    ["a comment", "<!-- hello -->", "a comment, a declaration or an entity"],
    ["a broken file", "<path", "not well formed"],
  ])("%s", (_, inside, problem) => {
    expect(problems("duck.svg", wrap(inside))).toContain(problem);
  });

  test("a file that is too large", () => {
    const path = `<path d="M0 0${"h1".repeat(largest / 2)}z"/>`;
    expect(problems("duck.svg", wrap(path))).toEqual([expect.stringMatching(/more than 4096$/)]);
  });

  test("a fixed size", () => {
    expect(problems("duck.svg", wrap("", ' width="9"'))).toContain("a fixed size");
  });
});

describe("the packaged icon", () => {
  const icon = (file: string) => readFileSync(join(icons, file));
  const signature = "89504e470d0a1a0a";
  const png = (bytes: Buffer) => {
    expect(bytes.subarray(0, 8).toString("hex")).toBe(signature);
    return [bytes.readUInt32BE(16), bytes.readUInt32BE(20)];
  };

  test("is one tile and one mark, with no other color", () => {
    const source = icon("icon.svg").toString();
    const colors = [...source.matchAll(/(?:fill|stroke|style)="([^"]*)"/g)].map(([, value]) => value);
    expect(colors).toEqual(["#1A282B", "#ECF2F4", "#ECF2F4"]);
  });

  test("has the pictures in their right size", () => {
    expect(png(icon("32x32.png"))).toEqual([32, 32]);
    expect(png(icon("128x128.png"))).toEqual([128, 128]);
    expect(png(icon("128x128@2x.png"))).toEqual([256, 256]);
  });

  test("has every size Windows asks for, with 32 first for development", () => {
    const file = icon("icon.ico");
    expect([file.readUInt16LE(0), file.readUInt16LE(2)]).toEqual([0, 1]);
    const sizes = Array.from({ length: file.readUInt16LE(4) }, (_, index) => {
      const entry = 6 + index * 16;
      const size = file.readUInt8(entry) || 256;
      const [length, start] = [file.readUInt32LE(entry + 8), file.readUInt32LE(entry + 12)];
      expect(start + length).toBeLessThanOrEqual(file.length);
      const picture = file.subarray(start, start + length);
      // Below 256 the entry is a bitmap, whose height counts the mask as well.
      if (size === 256) expect(png(picture)).toEqual([256, 256]);
      else expect([picture.readInt32LE(4), picture.readInt32LE(8)]).toEqual([size, size * 2]);
      return size;
    });
    expect(sizes[0]).toBe(32);
    expect([...sizes].sort((a, b) => a - b)).toEqual([
      16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256,
    ]);
  });

  test("has every size macOS asks for", () => {
    const file = icon("icon.icns");
    expect(file.toString("latin1", 0, 4)).toBe("icns");
    expect(file.readUInt32BE(4)).toBe(file.length);
    const kinds: Record<string, number> = {};
    for (let at = 8; at < file.length; at += file.readUInt32BE(at + 4)) {
      const picture = file.subarray(at + 8, at + file.readUInt32BE(at + 4));
      const isPicture = picture.subarray(0, 8).toString("hex") === signature;
      kinds[file.toString("latin1", at, at + 4)] = isPicture ? (png(picture)[0] ?? 0) : 0;
    }
    expect(kinds).toMatchObject({
      ic11: 32, ic12: 64, ic07: 128, ic13: 256, ic08: 256, ic14: 512, ic09: 512, ic10: 1024,
    });
    expect(Object.keys(kinds)).toEqual(expect.arrayContaining(["is32", "s8mk", "il32", "l8mk"]));
  });
});
