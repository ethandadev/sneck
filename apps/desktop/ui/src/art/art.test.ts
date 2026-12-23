import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, test } from "vitest";

const folder = import.meta.dirname;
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
  if (root.getAttribute("fill") === "none") found.push("no fill at all, so nothing would show");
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

  const [, , width = 0, height = 0] = root.getAttribute("viewBox")?.split(" ").map(Number) ?? [];
  for (const point of corners(root)) {
    const [x, y] = point.map((value) => Math.round(value * 100) / 100) as Point;
    if (x < 0 || y < 0 || x > width || y > height) found.push(`ink outside the frame at ${x} ${y}`);
  }
  return found;
}

type Point = [number, number];

/** Where every line and curve of a drawing starts and ends. The bulge of a curve and the
 * width of a line are not in it, so a drawing still has to be looked at. */
function corners(element: Element): Point[] {
  const at = (name: string) => Number(element.getAttribute(name) ?? 0);
  let points: Point[] = [...element.children].flatMap(corners);
  if (element.localName === "path") points = pathCorners(element.getAttribute("d") ?? "");
  if (element.localName === "rect") {
    const [left, top, right, bottom] = [at("x"), at("y"), at("x") + at("width"), at("y") + at("height")];
    points = [[left, top], [right, top], [right, bottom], [left, bottom]];
  }
  if (element.localName === "circle") {
    const [x, y, r] = [at("cx"), at("cy"), at("r")];
    points = [[x - r, y], [x + r, y], [x, y - r], [x, y + r]];
  }
  const steps = [...(element.getAttribute("transform") ?? "").matchAll(/(\w+)\(([^)]*)\)/g)];
  return steps.reduceRight((moved, [, kind, text = ""]) => {
    const [a = 0, b, c = 0] = numbersIn(text);
    if (kind === "translate") return moved.map(([x, y]): Point => [x + a, y + (b ?? 0)]);
    if (kind === "scale") return moved.map(([x, y]): Point => [x * a, y * (b ?? a)]);
    const [cos, sin] = [Math.cos((a * Math.PI) / 180), Math.sin((a * Math.PI) / 180)];
    return moved.map(([x, y]): Point => {
      const [dx, dy] = [x - (b ?? 0), y - c];
      return [(b ?? 0) + dx * cos - dy * sin, c + dx * sin + dy * cos];
    });
  }, points);
}

const numbersIn = (text: string) => [...text.matchAll(new RegExp(number, "g"))].map(Number);

/** The two flags of an arc may stand without a space, as in a5 5 0 0110 0. */
const arcNumbers = (text: string) => {
  const kinds = [number, number, number, "[01]", "[01]", number, number];
  const arc = new RegExp(kinds.map((kind) => `(${kind})`).join("[ ,]*"), "g");
  return [...text.matchAll(arc)].flatMap((found) => found.slice(1).map(Number));
};

function pathCorners(d: string) {
  const perCurve: Record<string, number> = { M: 2, L: 2, H: 1, V: 1, C: 6, S: 4, Q: 4, T: 2, A: 7 };
  const points: Point[] = [];
  let [x, y, startX, startY] = [0, 0, 0, 0];
  for (const [, letter = "", text = ""] of d.matchAll(/([a-z])([^a-z]*)/gi)) {
    const kind = letter.toUpperCase();
    if (kind === "Z") [x, y] = [startX, startY];
    const values = kind === "A" ? arcNumbers(text) : numbersIn(text);
    const count = perCurve[kind] ?? 0;
    for (let from = 0; count > 0 && from + count <= values.length; from += count) {
      const [beforeX, beforeY] = letter === kind ? [0, 0] : [x, y];
      const last = values.slice(from, from + count);
      if (kind !== "V") x = beforeX + (last.at(kind === "H" ? -1 : -2) ?? 0);
      if (kind !== "H") y = beforeY + (last.at(-1) ?? 0);
      if (kind === "M" && from === 0) [startX, startY] = [x, y];
      points.push([x, y]);
    }
  }
  return points;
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

test("no two drawings are the same, so the parade has two steps and the plant grows", () => {
  expect(new Set(files.map(read)).size).toBe(files.length);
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
    ["a line that leaves the frame", '<path d="M1 1h2v9z"/>', "ink outside the frame at 3 10"],
    ["a curve that ends outside", '<path d="M1 1a4 4 0 012 0 4 4 0 0110 0z"/>', "ink outside the frame at 13 1"],
    ["a moved shape outside", '<g transform="translate(5 0)scale(2)"><rect x="1" width="2" height="1"/></g>', "ink outside the frame at 11 2"],
    ["a turned shape outside", '<circle transform="rotate(90 1 1)" cx="5" cy="1" r="5"/>', "ink outside the frame at 1 10"],
  ])("%s", (_, inside, problem) => {
    expect(problems("duck.svg", wrap(inside))).toContain(problem);
  });

  test("a file that is too large", () => {
    const path = `<path d="M0 0${"h0".repeat(largest / 2)}z"/>`;
    expect(problems("duck.svg", wrap(path))).toEqual([expect.stringMatching(/more than 4096$/)]);
  });

  test("a drawing that shows nothing", () => {
    const nothing = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9" fill="none"/>';
    expect(problems("duck.svg", nothing)).toEqual(["no fill at all, so nothing would show"]);
  });

  test("a fixed size", () => {
    expect(problems("duck.svg", wrap("", ' width="9"'))).toContain("a fixed size");
  });
});
