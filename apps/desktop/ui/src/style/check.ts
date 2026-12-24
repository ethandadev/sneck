// The rules for style sheets and scripts. The tests run them on every file, and
// on samples that must fail.

export interface Declaration {
  selector: string;
  property: string;
  value: string;
  line: number;
}

/** Reads the declarations out of a style sheet. Nested rules get the selectors
 * around them, so nothing hides in one. */
export function declarationsOf(css: string): Declaration[] {
  const text = css.replace(/\/\*[\s\S]*?\*\//g, (comment) => comment.replace(/[^\n]/g, " "));
  const found: Declaration[] = [];
  const open: string[] = [];
  let start = 0;
  const take = (end: number) => {
    const piece = text.slice(start, end).trim();
    const colon = piece.indexOf(":");
    if (piece !== "" && colon > 0 && open.length > 0) {
      const lead = text.slice(start, end).search(/\S/);
      found.push({
        selector: open.join(" "),
        property: piece.slice(0, colon).trim(),
        value: piece.slice(colon + 1).trim(),
        line: text.slice(0, start + lead).split("\n").length,
      });
    }
  };
  let depth = 0;
  let quote = "";
  for (let at = 0; at < text.length; at += 1) {
    const letter = text.charAt(at);
    if (quote) {
      if (letter === quote) quote = "";
    } else if (letter === '"' || letter === "'") quote = letter;
    else if (letter === "(") depth += 1;
    else if (letter === ")") depth -= 1;
    else if (depth > 0) continue;
    else if (letter === "{") {
      open.push(text.slice(start, at).trim());
      start = at + 1;
    } else if (letter === ";" || letter === "}") {
      take(at);
      if (letter === "}") open.pop();
      start = at + 1;
    }
  }
  return found;
}

const colorWords =
  /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch|color|color-mix)\(|\b(?:white|black|red|green|blue|yellow|orange|purple|gray|grey)\b/i;
/** Only the sizes of the layout itself may be numbers: the whole, a half, a turn. */
const length = /(?<![\w.#-])-?\d*\.?\d+(?:px|rem|em|pt|ch|ex|vw|vh|vmin|vmax|ms|s)\b/i;
const percent = /(?<![\w.-])(-?\d*\.?\d+)%/g;
/** Skeleton shapes and shares of a row, which have no meaning of their own. */
const allowedPercents = new Set(["0", "-100", "100", "50", "40", "28", "90", "60", "25"]);
const systemColors = /\b(?:Highlight|HighlightText|CanvasText|Canvas|ButtonText|LinkText)\b/;

/** Only these two move without a new layout of the page. */
const mayMove = new Set(["transform", "opacity", "none"]);

/** The first word of each part of a list, such as the names of what moves. */
function firstWords(list: string): string[] {
  const parts = list.replace(/\((?:[^()]|\([^()]*\))*\)/g, "").split(",");
  return parts.map((part) => part.trim().split(/\s/)[0] ?? "");
}

/** Tokens that have a leave color and another name. With one of them the color
 * could stand anywhere, and no other check would notice. */
export function leaveTwins(values: ReadonlyMap<string, string>): string[] {
  const colorsIn = (value: string) => value.toLowerCase().match(/#[0-9a-f]{3,8}/g) ?? [];
  const isLeave = (name: string) => name.startsWith("--sneck-leave");
  const leaves = new Set([...values].flatMap(([name, value]) => (isLeave(name) ? colorsIn(value) : [])));
  return [...values]
    .filter(([name]) => !isLeave(name))
    .filter(([, value]) => value.includes("--sneck-leave") || colorsIn(value).some((one) => leaves.has(one)))
    .map(([name]) => name);
}

/** Everything in a style sheet that breaks the rules. */
export function problemsOf(css: string, options: { mayLeave: boolean }): string[] {
  const problems: string[] = [];
  for (const { selector, property, value, line } of declarationsOf(css)) {
    const say = (what: string) => problems.push(`line ${line}: ${property}: ${value}: ${what}`);
    const own = property.startsWith("--");
    if (own && property.startsWith("--sneck-") && !/var\(--sneck-/.test(value)) {
      say("a token gets its value in tokens.css");
    }
    if (colorWords.test(value.replace(/var\([^)]*\)/g, ""))) say("a color outside tokens.css");
    if (length.test(value)) say("a size or time outside tokens.css");
    for (const [, number = ""] of value.matchAll(percent)) {
      if (!allowedPercents.has(number)) say(`${number}% is no share of the layout`);
    }
    if (property === "z-index" && !/^var\(--sneck-layer-[a-z]+\)$/.test(value)) {
      say("not a named layer");
    }
    if (property === "font-weight" && !/^var\(--sneck-weight-/.test(value)) say("not a weight");
    if (property === "opacity" && value !== "0" && value !== "1") {
      say("a see-through text has another contrast than its token");
    }
    if (/^transition(?:-property)?$/.test(property) || /@keyframes/.test(selector)) {
      const moved = selector.includes("@keyframes") ? [property] : firstWords(value);
      for (const name of moved) {
        if (!mayMove.has(name)) say(`moves ${name} and not only transform and opacity`);
      }
    }
    if (/gradient\(|backdrop-filter|filter:\s*blur/.test(`${property}: ${value}`)) {
      say("gradients and glass are not part of the look");
    }
    if (property === "forced-color-adjust" || systemColors.test(value)) {
      if (!selector.includes("forced-colors")) say("system colors belong in forced colors");
    }
    if (value.includes("--sneck-leave") && !options.mayLeave) {
      say("the leave color means that something leaves the computer, so only leave.css uses it");
    }
    if (options.mayLeave && value.includes("--sneck-leave") && !/\.leave-[a-z]+/.test(selector)) {
      say("only a leave class may have the leave color");
    }
  }
  return problems;
}

/** What a script must not do: carry its own colors, sizes or times, or use the
 * leave color without the parts of the kit that say what leaves. */
export function scriptProblemsOf(source: string, isLeaveFile: boolean): string[] {
  const text = source.replace(/\/\*[\s\S]*?\*\/|(?<!:)\/\/.*$/gm, "");
  const problems: string[] = [];
  if (/["'`]#[0-9a-f]{3,8}["'`]|\brgba?\(/i.test(text)) problems.push("a color in a script");
  const styles = [...text.matchAll(/\bstyle=\{\{([^}]*)\}/g)].map(([, inner = ""]) => inner);
  const isOwnSize = styles.some((inner) => /:\s*["'`]?-?\d*\.?\d/.test(inner));
  if (isOwnSize || /["'`(\s]-?\d*\.?\d+(?:px|rem|em|vw|vh|ms)["'`)\s]/.test(text)) {
    problems.push("a size or time in a script");
  }
  if (/--sneck-leave/.test(text)) problems.push("the leave color in a script");
  if (!isLeaveFile && /["'` ]leave-(?!piece\b)[a-z]+/.test(text)) {
    problems.push("a leave class outside of Leave.tsx");
  }
  return problems;
}
