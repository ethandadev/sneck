import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { inflateSync } from "node:zlib";
import { describe, expect, test } from "vitest";

const icons = join(import.meta.dirname, "../../../src-tauri/icons");
const drawing = (name: string) => readFileSync(join(import.meta.dirname, name), "utf8");

type Numbers = readonly number[];
type Table = Record<string, Numbers>;
interface Make {
  tileColor: string;
  markColor: string;
  mac: Table;
  windows: Table;
  tray: Table;
  menuBar: Table;
  inside: Table;
  icon(size: number, numbers: Numbers | undefined): string;
  bare(size: number, numbers: Numbers | undefined, color: string): string;
}
const make = (await import(/* @vite-ignore */ pathToFileURL(join(icons, "make.mjs")).href)) as Make;

interface Picture {
  size: number;
  /** The color of a pixel as #RRGGBBAA. */
  at(x: number, y: number): string;
}

function picture(size: number, rgba: Uint8Array): Picture {
  expect(rgba).toHaveLength(size * size * 4);
  const at = (x: number, y: number) => {
    const from = 4 * (y * size + x);
    return `#${Buffer.from(rgba.subarray(from, from + 4)).toString("hex").toUpperCase()}`;
  };
  return { size, at };
}

const signature = "89504e470d0a1a0a";
const isPng = (bytes: Buffer) => bytes.subarray(0, 8).toString("hex") === signature;

function nearest(left: number, above: number, corner: number) {
  const [a, b, c] = [Math.abs(above - corner), Math.abs(left - corner), Math.abs(left + above - 2 * corner)];
  if (a <= b && a <= c) return left;
  return b <= c ? above : corner;
}

/** Reads the one kind of PNG that make.mjs writes: 8 bits, red, green, blue and alpha. */
function png(bytes: Buffer): Picture {
  expect(isPng(bytes)).toBe(true);
  const [width, height] = [bytes.readUInt32BE(16), bytes.readUInt32BE(20)];
  expect([height, ...bytes.subarray(24, 29)]).toEqual([width, 8, 6, 0, 0, 0]);
  const packed: Buffer[] = [];
  for (let from = 8; from < bytes.length; from += 12 + bytes.readUInt32BE(from)) {
    const data = bytes.subarray(from + 8, from + 8 + bytes.readUInt32BE(from));
    if (bytes.toString("latin1", from + 4, from + 8) === "IDAT") packed.push(data);
  }
  const rows = inflateSync(Buffer.concat(packed));
  const row = width * 4;
  expect(rows).toHaveLength(height * (row + 1));
  const rgba = new Uint8Array(height * row);
  for (let y = 0; y < height; y += 1) {
    const from = y * (row + 1);
    const filter = rows[from] ?? 0;
    for (let x = 0; x < row; x += 1) {
      const to = y * row + x;
      const left = x < 4 ? 0 : (rgba[to - 4] ?? 0);
      const above = rgba[to - row] ?? 0;
      let guess = 0;
      if (filter === 1) guess = left;
      if (filter === 2) guess = above;
      if (filter === 3) guess = (left + above) >> 1;
      if (filter === 4) guess = nearest(left, above, x < 4 ? 0 : (rgba[to - row - 4] ?? 0));
      rgba[to] = (rows[from + 1 + x] ?? 0) + guess;
    }
  }
  return picture(width, rgba);
}

/** The pictures of an .ico file. Below 256 they are bitmaps, upside down and with a mask. */
function ico(file: Buffer): Picture[] {
  expect([file.readUInt16LE(0), file.readUInt16LE(2)]).toEqual([0, 1]);
  return Array.from({ length: file.readUInt16LE(4) }, (_, index) => {
    const entry = 6 + index * 16;
    const size = file.readUInt8(entry) || 256;
    const [length, start] = [file.readUInt32LE(entry + 8), file.readUInt32LE(entry + 12)];
    const data = file.subarray(start, start + length);
    expect(data).toHaveLength(length);
    if (size === 256) return png(data);
    const maskRow = Math.ceil(size / 32) * 4;
    expect([data.readInt32LE(4), data.readInt32LE(8), data.readUInt16LE(14)]).toEqual([size, size * 2, 32]);
    expect(length).toBe(40 + size * size * 4 + maskRow * size);
    const rgba = new Uint8Array(size * size * 4);
    let wrongMask = 0;
    for (let y = 0; y < size; y += 1) {
      for (let x = 0; x < size; x += 1) {
        const from = 40 + 4 * ((size - 1 - y) * size + x);
        const [blue = 0, green = 0, red = 0, alpha = 0] = data.subarray(from, from + 4);
        rgba.set([red, green, blue, alpha], 4 * (y * size + x));
        const mask = data[40 + size * size * 4 + (size - 1 - y) * maskRow + (x >> 3)] ?? 0;
        const hidden = ((mask >> (7 - (x & 7))) & 1) === 1;
        if (hidden !== (alpha === 0)) wrongMask += 1;
      }
    }
    expect(wrongMask).toBe(0);
    return picture(size, rgba);
  });
}

/** The pictures of an .icns file. The two oldest sizes keep color and alpha apart. */
function icns(file: Buffer): Record<string, Picture> {
  expect(file.toString("latin1", 0, 4)).toBe("icns");
  expect(file.readUInt32BE(4)).toBe(file.length);
  const entries = new Map<string, Buffer>();
  for (let from = 8; from < file.length; from += file.readUInt32BE(from + 4)) {
    const data = file.subarray(from + 8, from + file.readUInt32BE(from + 4));
    entries.set(file.toString("latin1", from, from + 4), data);
  }
  const pictures: Record<string, Picture> = {};
  for (const [kind, data] of entries) if (isPng(data)) pictures[kind] = png(data);
  for (const [kind, alphaKind, size] of [["is32", "s8mk", 16], ["il32", "l8mk", 32]] as const) {
    const colors: number[] = [];
    const packed = entries.get(kind) ?? Buffer.alloc(0);
    for (let from = 0; from < packed.length; ) {
      const head = packed[from] ?? 0;
      if (head < 128) colors.push(...packed.subarray(from + 1, from + head + 2));
      else colors.push(...Array<number>(head - 125).fill(packed[from + 1] ?? 0));
      from += head < 128 ? head + 2 : 2;
    }
    expect(colors).toHaveLength(size * size * 3);
    const alpha = entries.get(alphaKind) ?? Buffer.alloc(0);
    const rgba = Array.from(alpha, (value, index) =>
      [0, 1, 2].map((channel) => colors[channel * size * size + index] ?? 0).concat(value),
    );
    pictures[kind] = picture(size, Uint8Array.from(rgba.flat()));
  }
  return pictures;
}

/** Compares a picture with its numbers: where the mark begins and ends, its hole, and what is beside it. */
function expectMark({ size, at }: Picture, numbers: Numbers | undefined, ink: string, ground: string) {
  const [start = 0, armEnd = 0, left = 0, right = 0, top = 0, gapTop = 0, gapBottom = 0, bottom = 0, hole = 0] =
    numbers ?? [];
  const middle = Math.floor((gapTop + gapBottom) / 2);
  const pivotX = start + (gapBottom - gapTop) / Math.sqrt(5);
  const pivotY = (gapTop + gapBottom + armEnd - pivotX) / 2;
  const found = {
    size,
    post: [at(left, top), at(right - 1, gapTop - 1), at(left, gapBottom), at(right - 1, bottom - 1)],
    arm: [at(armEnd - 1, middle), at(armEnd - 3, middle)],
    pivot: at(Math.floor(pivotX), Math.floor(pivotY)),
    beside: [at(left - 1, top), at(right, bottom - 1), at(left, gapTop), at(right - 1, gapBottom - 1), at(armEnd, middle)],
  };
  expect(found).toEqual({
    size,
    post: Array(4).fill(ink),
    arm: Array(2).fill(ink),
    pivot: hole > 0 ? ground : ink,
    beside: Array(5).fill(ground),
  });
}

function expectTile(found: Picture, numbers: Numbers | undefined) {
  const [margin = 0, , ...rest] = numbers ?? [];
  const { size, at } = found;
  const [middle, last] = [size / 2, size - 1];
  const tile = `${make.tileColor}FF`;
  expectMark(found, rest, `${make.markColor}FF`, tile);
  expect([at(middle, margin), at(margin, middle), at(last - margin, middle), at(middle, last - margin)]).toEqual(Array(4).fill(tile));
  expect([at(0, 0), at(middle, 0), at(0, middle), at(last, middle), at(middle, last), at(last, last)]).toEqual(Array(6).fill("#00000000"));
}

describe("the mark", () => {
  const file = (name: string) => readFileSync(join(icons, name));

  test("has every upright edge on a whole pixel", () => {
    for (const table of [make.mac, make.windows]) {
      for (const [margin, , ...numbers] of Object.values(table)) {
        expect([margin, ...numbers.slice(0, -1)].every(Number.isInteger)).toBe(true);
      }
    }
    for (const numbers of [make.tray, make.menuBar, make.inside].flatMap(Object.values<Numbers>)) {
      expect(numbers.slice(0, -1).every(Number.isInteger)).toBe(true);
    }
  });

  test("has no hole in the menu bar and the notification area", () => {
    expect([make.tray, make.menuBar].flatMap(Object.values<Numbers>).map((all) => all.at(-1))).toEqual(Array(10).fill(0));
  });

  test("is the same in the drawings and in make.mjs", () => {
    expect(drawing("icon.svg")).toBe(make.bare(1024, make.inside[1024], "var(--sneck-line)"));
    expect(drawing("icon-32.svg")).toBe(make.bare(32, make.inside[32], "var(--sneck-line)"));
    expect(drawing("menu-bar-18.svg")).toBe(make.bare(18, make.menuBar[18], "var(--sneck-text)"));
    expect(drawing("tray-16.svg")).toBe(make.bare(16, make.tray[16], "var(--sneck-text)"));
    expect(file("icon.svg").toString()).toBe(make.icon(1024, make.mac[1024]));
  });

  test("is one tile and one mark in the packaged icon, with no other color", () => {
    const source = file("icon.svg").toString();
    const colors = [...source.matchAll(/(?:fill|stroke|style)="([^"]*)"/g)].map(([, value]) => value);
    expect(colors).toEqual(["#1A282B", "#ECF2F4", "#ECF2F4"]);
  });

  test("is drawn in the .png files", () => {
    expectTile(png(file("32x32.png")), make.mac[32]);
    expectTile(png(file("128x128.png")), make.mac[128]);
    expectTile(png(file("128x128@2x.png")), make.mac[256]);
  });

  test("is drawn in icon.ico in every size Windows asks for, with 32 first for development", () => {
    const pictures = ico(file("icon.ico"));
    expect(pictures.map(({ size }) => size)).toEqual([
      32, 16, 20, 24, 30, 36, 40, 48, 60, 64, 72, 80, 96, 256,
    ]);
    for (const found of pictures) expectTile(found, make.windows[found.size]);
  });

  test("is drawn in icon.icns in every size macOS asks for", () => {
    const pictures = icns(file("icon.icns"));
    expect(Object.fromEntries(Object.entries(pictures).map(([kind, { size }]) => [kind, size]))).toEqual({
      is32: 16, il32: 32, ic11: 32, ic12: 64, ic07: 128, ic13: 256, ic08: 256, ic14: 512, ic09: 512, ic10: 1024,
    });
    for (const found of Object.values(pictures)) expectTile(found, make.mac[found.size]);
  });

  test("is drawn in black on nothing for the notification area and the menu bar", () => {
    const small = readdirSync(icons).filter((name) => /^(?:tray|menu-bar)-/.test(name));
    expect(small.sort()).toEqual(
      ["menu-bar-36.png", ...Object.keys(make.tray).map((size) => `tray-${size}.png`)].sort(),
    );
    for (const name of small) {
      const found = png(file(name));
      expect(name).toContain(`-${found.size}.png`);
      const numbers = (name.startsWith("tray") ? make.tray : make.menuBar)[found.size];
      expectMark(found, numbers, "#000000FF", "#00000000");
    }
  });
});
