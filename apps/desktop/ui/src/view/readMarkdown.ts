/** Markdown as a tree. HTML in it stays text, so nothing in a text can become
 * part of the page. */
export type Block =
  | { kind: "heading"; level: number; inline: Inline[] }
  | { kind: "paragraph"; inline: Inline[] }
  | { kind: "code"; language: string; text: string }
  | { kind: "quote"; blocks: Block[] }
  | { kind: "list"; ordered: boolean; start: number; items: ListItem[] }
  | { kind: "table"; head: Inline[][]; align: Align[]; rows: Inline[][][] }
  | { kind: "rule" };

export interface ListItem {
  /** For a list of tasks. */
  done?: boolean;
  blocks: Block[];
}

export type Align = "start" | "center" | "end";

export type Inline =
  | { kind: "text"; text: string }
  | { kind: "strong" | "emphasis" | "deleted"; inline: Inline[] }
  | { kind: "code"; text: string }
  | { kind: "link"; url: string; inline: Inline[] }
  | { kind: "image"; url: string; words: string }
  | { kind: "break" };

// Deeper than anything a person writes, and shallow enough for the stack.
const DEEPEST = 12;

export function readMarkdown(source: string): Block[] {
  return blocksOf(source.replace(/\r\n?/g, "\n").replaceAll("\t", "    ").split("\n"), 0);
}

// Texts come from extensions and pages, so none of these may take longer than
// the text is long. That is why some things here are loops and not patterns.
const fence = /^ {0,3}(`{3,}|~{3,})\s*([^`\s]*)[^`]*$/;
const heading = /^ {0,3}(#{1,6})(?:\s+(.*))?$/;
const rule = /^ {0,3}(?:(?:\*\s*){3,}|(?:-\s*){3,}|(?:_\s*){3,})$/;
const bullet = /^( {0,3})([-*+]|\d{1,9}[.)])( +|$)(.*)$/;
const quote = /^ {0,3}> ?(.*)$/;
const tableRule = /^ {0,3}\|?\s*:?-+:?\s*(?:\|\s*:?-+:?\s*)*\|?\s*$/;

function blocksOf(lines: string[], depth: number): Block[] {
  const blocks: Block[] = [];
  let at = 0;
  const line = (index: number) => lines[index] ?? "";
  while (at < lines.length) {
    const now = line(at);
    if (now.trim() === "") {
      at += 1;
      continue;
    }
    const opened = fence.exec(now);
    if (opened) {
      const [, marks = "", language = ""] = opened;
      const text: string[] = [];
      const closes = new RegExp(`^ {0,3}\\${marks.charAt(0)}{${marks.length},}\\s*$`);
      for (at += 1; at < lines.length && !closes.test(line(at)); at += 1) text.push(line(at));
      at += 1;
      blocks.push({ kind: "code", language, text: text.join("\n") });
      continue;
    }
    const title = heading.exec(now);
    if (title) {
      const [, marks = "", words = ""] = title;
      const text = words.trimEnd();
      // Marks may stand at the end too.
      const inner = withoutEnd(text, "#");
      const isClosed = inner === "" || inner !== inner.trimEnd();
      const inline = inlineOf(isClosed ? inner.trimEnd() : text);
      blocks.push({ kind: "heading", level: marks.length, inline });
      at += 1;
      continue;
    }
    if (rule.test(now)) {
      blocks.push({ kind: "rule" });
      at += 1;
      continue;
    }
    if (quote.test(now) && depth < DEEPEST) {
      const inner: string[] = [];
      for (; at < lines.length && line(at).trim() !== ""; at += 1) {
        inner.push(quote.exec(line(at))?.[1] ?? line(at));
      }
      blocks.push({ kind: "quote", blocks: blocksOf(inner, depth + 1) });
      continue;
    }
    if (bullet.test(now) && depth < DEEPEST) {
      const [list, next] = listAt(lines, at, depth);
      blocks.push(list);
      at = next;
      continue;
    }
    if (now.includes("|") && tableRule.test(line(at + 1)) && line(at + 1).includes("-")) {
      const head = cells(now);
      const align = cells(line(at + 1)).map(alignOf);
      if (head.length === align.length) {
        const rows: Inline[][][] = [];
        for (at += 2; at < lines.length && line(at).includes("|"); at += 1) {
          const row = cells(line(at));
          rows.push(head.map((_, column) => inlineOf(row[column] ?? "")));
        }
        blocks.push({ kind: "table", head: head.map((cell) => inlineOf(cell)), align, rows });
        continue;
      }
    }
    const text: string[] = [];
    for (; at < lines.length && !startsBlock(lines, at, text.length > 0); at += 1) {
      text.push(line(at));
    }
    blocks.push({ kind: "paragraph", inline: inlineOf(text.join("\n").trim()) });
  }
  return blocks;
}

function startsBlock(lines: string[], at: number, isRunning: boolean): boolean {
  const line = lines[at] ?? "";
  if (line.trim() === "") return true;
  if (!isRunning) return false;
  const item = bullet.exec(line);
  // "1986. What a year" in a paragraph is no list.
  const isItem = item !== null && item[4] !== "" && /^(?:[-*+]|1[.)])$/.test(item[2] ?? "");
  return fence.test(line) || heading.test(line) || rule.test(line) || quote.test(line) || isItem;
}

function listAt(lines: string[], start: number, depth: number): [Block, number] {
  const first = bullet.exec(lines[start] ?? "");
  const ordered = /\d/.test(first?.[2] ?? "");
  const items: ListItem[] = [];
  let at = start;
  while (at < lines.length) {
    const match = bullet.exec(lines[at] ?? "");
    if (!match || /\d/.test(match[2] ?? "") !== ordered || rule.test(lines[at] ?? "")) break;
    const [, lead = "", mark = "", gap = "", rest = ""] = match;
    const indent = lead.length + mark.length + Math.min(4, Math.max(1, gap.length));
    const inner = [rest];
    for (at += 1; at < lines.length; at += 1) {
      const line = lines[at] ?? "";
      const isEmpty = line.trim() === "";
      const isInside = line.startsWith(" ".repeat(indent));
      if (isEmpty) {
        const next = lines[at + 1] ?? "";
        if (!next.startsWith(" ".repeat(indent)) && !bullet.test(next)) break;
        inner.push("");
      } else if (isInside) inner.push(line.slice(indent));
      else if (bullet.test(line) || startsBlock(lines, at, true) || inner.at(-1) === "") break;
      else inner.push(line.trim());
    }
    const task = /^\[([ xX])\]\s+/.exec(inner[0] ?? "");
    if (task) inner[0] = (inner[0] ?? "").slice(task[0].length);
    items.push({
      ...(task ? { done: task[1] !== " " } : {}),
      blocks: blocksOf(inner, depth + 1),
    });
    while (at < lines.length && (lines[at] ?? "").trim() === "" && bullet.test(lines[at + 1] ?? "")) {
      at += 1;
    }
  }
  const from = Number.parseInt(first?.[2] ?? "1", 10) || 0;
  return [{ kind: "list", ordered, start: from, items }, at];
}

function cells(line: string): string[] {
  const inner = line.trim().replace(/^\|/, "").replace(/(?<!\\)\|$/, "");
  return inner.split(/(?<!\\)\|/).map((cell) => cell.trim().replaceAll("\\|", "|"));
}

function alignOf(cell: string): Align {
  if (cell.startsWith(":") && cell.endsWith(":")) return "center";
  return cell.endsWith(":") ? "end" : "start";
}

const entities: Record<string, string> = {
  amp: "&",
  lt: "<",
  gt: ">",
  quot: '"',
  apos: "'",
  nbsp: "\u00a0",
};
const endOfSentence = ".,;:!?'\")]*_~";
const address = /^(?:https?:\/\/|mailto:)[^\s<>]+/i;

/** The text without those of the letters that stand at its end. */
function withoutEnd(text: string, letters: string): string {
  let end = text.length;
  while (end > 0 && letters.includes(text.charAt(end - 1))) end -= 1;
  return text.slice(0, end);
}

/** For every bracket that opens, the place of the one that closes it. */
function bracketsOf(text: string): ReadonlyMap<number, number> {
  const pairs = new Map<number, number>();
  const open: number[] = [];
  for (let at = 0; at < text.length; at += 1) {
    const letter = text.charAt(at);
    if (letter === "\\") at += 1;
    else if (letter === "[") open.push(at);
    else if (letter === "]") {
      const from = open.pop();
      if (from !== undefined) pairs.set(from, at);
    }
  }
  return pairs;
}

export function inlineOf(text: string, depth = 0): Inline[] {
  const brackets = bracketsOf(text);
  // A mark that nothing closes is not closed for a later one either.
  const unclosed = new Set<string>();
  const parts: Inline[] = [];
  let plain = "";
  const add = (part: Inline) => {
    if (plain !== "") parts.push({ kind: "text", text: plain });
    plain = "";
    parts.push(part);
  };
  let at = 0;
  while (at < text.length) {
    const rest = text.slice(at);
    const letter = text.charAt(at);
    if (letter === "\\" && /^\\[!-/:-@[-`{-~]/.test(rest)) {
      plain += rest.charAt(1);
      at += 2;
      continue;
    }
    if (letter === "\n") {
      const isMarked = plain.endsWith("\\");
      const isBreak = isMarked || plain.endsWith("  ");
      plain = isMarked ? plain.slice(0, -1) : withoutEnd(plain, " ");
      if (isBreak) add({ kind: "break" });
      else plain += " ";
      at += 1;
      continue;
    }
    if (letter === "`") {
      const marks = /^`+/.exec(rest)?.[0] ?? "`";
      const end = new RegExp(`(?<!\`)${marks}(?!\`)`).exec(rest.slice(marks.length));
      if (end) {
        const code = rest.slice(marks.length, marks.length + end.index);
        const isPadded = /^ .*\S.* $/.test(code);
        add({ kind: "code", text: isPadded ? code.slice(1, -1) : code });
        at += marks.length * 2 + end.index;
        continue;
      }
      plain += marks;
      at += marks.length;
      continue;
    }
    if (letter === "&") {
      const entity = /^&(?:#(\d{1,7})|#x([0-9a-f]{1,6})|([a-z]+));/i.exec(rest);
      const code = entity?.[1] ? Number(entity[1]) : Number.parseInt(entity?.[2] ?? "", 16);
      const known =
        entities[entity?.[3]?.toLowerCase() ?? ""] ??
        (code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : undefined);
      plain += known ?? "&";
      at += known && entity ? entity[0].length : 1;
      continue;
    }
    if (depth < DEEPEST) {
      const link = linkAt(text, at, brackets, depth);
      if (link) {
        add(link.part);
        at += link.length;
        continue;
      }
      const own = /^<((?:https?:\/\/|mailto:)[^\s<>]+)>/i.exec(rest);
      if (own?.[1]) {
        add({ kind: "link", url: own[1], inline: [{ kind: "text", text: own[1] }] });
        at += own[0].length;
        continue;
      }
      const bare = /[\p{L}\p{N}]/u.test(plain.slice(-1)) ? null : address.exec(rest);
      if (bare) {
        const url = withoutEnd(bare[0], endOfSentence);
        add({ kind: "link", url, inline: [{ kind: "text", text: url }] });
        at += url.length;
        continue;
      }
      const span = spanAt(text, at, unclosed);
      if (span) {
        add({ kind: span.kind, inline: inlineOf(span.inner, depth + 1) });
        at += span.length;
        continue;
      }
    }
    plain += letter;
    at += 1;
  }
  if (plain !== "") parts.push({ kind: "text", text: plain });
  return parts;
}

const spans = [
  ["**", "strong"],
  ["__", "strong"],
  ["~~", "deleted"],
  ["*", "emphasis"],
  ["_", "emphasis"],
] as const;

function spanAt(text: string, at: number, unclosed: Set<string>) {
  const before = text.charAt(at - 1);
  for (const [mark, kind] of spans) {
    if (unclosed.has(mark) || !text.startsWith(mark, at)) continue;
    const from = at + mark.length;
    if (/^\s?$/.test(text.charAt(from))) return undefined;
    // An underscore inside a word is part of a name.
    if (mark.startsWith("_") && /[\p{L}\p{N}]/u.test(before)) return undefined;
    for (let end = text.indexOf(mark, from); end !== -1; end = text.indexOf(mark, end + 1)) {
      const after = text.charAt(end + mark.length);
      const isPart = mark.length === 1 && (after === mark || text.charAt(end - 1) === mark);
      if (/\s|\\/.test(text.charAt(end - 1)) || isPart || end === from) continue;
      if (mark.startsWith("_") && /[\p{L}\p{N}]/u.test(after)) continue;
      return { kind, inner: text.slice(from, end), length: end + mark.length - at };
    }
    unclosed.add(mark);
  }
  return undefined;
}

const target =
  /^\(\s{0,9}(?:<([^<>\n]*)>|((?:[^\s()\\]|\\.|\([^\s()]*\))*))(?:\s{1,9}(?:"[^"]*"|'[^']*'|\([^)]*\)))?\s{0,9}\)/;

function linkAt(
  text: string,
  at: number,
  brackets: ReadonlyMap<number, number>,
  depth: number,
): { part: Inline; length: number } | undefined {
  const isImage = text.charAt(at) === "!";
  const from = isImage ? at + 1 : at;
  const end = brackets.get(from);
  if (end === undefined || text.charAt(end + 1) !== "(") return undefined;
  const words = text.slice(from + 1, end);
  const found = target.exec(text.slice(end + 1));
  if (!found) return undefined;
  const url = (found[1] ?? found[2] ?? "").replace(/\\(.)/g, "$1");
  return {
    part: isImage
      ? { kind: "image", url, words }
      : { kind: "link", url, inline: inlineOf(words, depth + 1) },
    length: end + 1 + found[0].length - at,
  };
}
