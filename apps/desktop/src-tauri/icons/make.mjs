// Draws every picture of the mark: the packaged icon, the small icons for the
// menu bar and the notification area, and the four files the interface uses.
// Run it after changing a number here:
//   node apps/desktop/src-tauri/icons/make.mjs
//
// Every size has its own numbers, so that each upright edge falls on a whole
// pixel. mark.test.ts checks that the files still match them.

import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

export const tileColor = "#1A282B";
export const markColor = "#ECF2F4";

// size: [tile margin, tile radius, left, arm end, post left, post right, top,
//        gap top, gap bottom, bottom, hole radius]
//
// Mac: the tile is 824 wide on a 1024 canvas, which is Apple's older icon grid.
// macOS 26 has its own shape and may put other icons on a gray plate. What it does
// with ours is not tested, see docs/manual-checks/app-icon.md.
export const mac = {
  16: [1, 3.5, 3, 10, 11, 13, 3, 6, 10, 13, 0],
  32: [3, 6.5, 7, 19, 20, 24, 7, 13, 19, 25, 0],
  64: [6, 13, 15, 38, 40, 48, 15, 26, 38, 49, 2],
  128: [13, 25, 29, 77, 81, 97, 29, 52, 76, 99, 4],
  256: [25, 50, 58, 154, 162, 194, 58, 104, 152, 198, 9],
  512: [50, 100, 116, 308, 324, 388, 116, 208, 304, 396, 18],
  1024: [100, 200, 232, 616, 648, 776, 232, 416, 608, 792, 36],
};
// Windows: Microsoft's grid gives a square tile 42 of 48 and a radius of 2. The
// tile disappears on a dark taskbar, so the mark fills at least 3/4 of its width.
export const windows = {
  16: [1, 1, 2, 10, 11, 14, 2, 6, 10, 14, 0],
  20: [1, 1, 3, 13, 14, 17, 3, 8, 12, 17, 0],
  24: [2, 1, 4, 15, 16, 20, 4, 9, 15, 20, 0],
  30: [2, 1, 5, 19, 20, 25, 5, 12, 18, 25, 0],
  32: [2, 1.5, 5, 21, 22, 27, 5, 12, 20, 27, 0],
  36: [2, 1.5, 6, 23, 24, 30, 6, 14, 22, 30, 0],
  40: [3, 1.5, 7, 25, 27, 33, 7, 16, 24, 33, 1.5],
  48: [3, 2, 8, 30, 32, 40, 8, 19, 29, 40, 2],
  60: [4, 2.5, 10, 39, 41, 50, 10, 23, 37, 50, 2.5],
  64: [4, 2.5, 11, 41, 43, 53, 11, 25, 39, 53, 2.5],
  72: [4, 3, 12, 46, 49, 60, 12, 28, 44, 60, 3],
  80: [5, 3.5, 13, 51, 54, 67, 13, 31, 49, 67, 3.5],
  96: [6, 4, 16, 61, 65, 80, 16, 37, 59, 80, 4],
  256: [16, 10.5, 43, 163, 173, 213, 43, 99, 157, 213, 11],
};
// Without a tile, so without the first two numbers. Windows asks for 16 at 100%
// and in proportion at every other scale, for example 28 at 175%.
export const tray = {
  16: [1, 11, 12, 15, 1, 6, 10, 15, 0],
  20: [1, 14, 15, 19, 1, 7, 13, 19, 0],
  24: [1, 17, 18, 23, 1, 9, 15, 23, 0],
  28: [1, 20, 21, 27, 1, 10, 18, 27, 0],
  32: [2, 22, 24, 30, 2, 12, 20, 30, 0],
  40: [2, 28, 30, 38, 2, 14, 26, 38, 0],
  48: [3, 33, 36, 45, 3, 18, 30, 45, 0],
  64: [4, 44, 48, 60, 4, 24, 40, 60, 0],
};
export const menuBar = {
  18: [1, 13, 14, 17, 1, 7, 11, 17, 0],
  36: [2, 26, 28, 34, 2, 14, 22, 34, 0],
};
export const inside = {
  32: [2, 22, 24, 30, 2, 11, 21, 30, 1.75],
  1024: [76, 692, 744, 948, 64, 360, 664, 960, 58],
};

const round = (value) => Math.round(value * 100) / 100;

/** The latch: a post with a gap, and an arm that rises 1 in 2 and stops short. */
export function mark([left, armEnd, postLeft, postRight, top, gapTop, gapBottom, bottom, hole]) {
  const slope = Math.sqrt(5);
  const radius = (gapBottom - gapTop) / slope;
  const x = left + radius;
  const y = (gapTop + gapBottom) / 2 + (armEnd - x) / 2;
  const [dx, dy] = [radius / slope, (2 * radius) / slope];
  const r = round(radius);
  const pivot = hole
    ? `M${round(x)} ${round(y - hole)}a${hole} ${hole} 0 1 0 0 ${2 * hole} ${hole} ${hole} 0 0 0 0-${2 * hole}z`
    : "";
  return [
    `M${postLeft} ${top}H${postRight}V${gapTop}H${postLeft}zM${postLeft} ${gapBottom}H${postRight}V${bottom}H${postLeft}z`,
    `M${armEnd} ${gapTop}V${gapBottom}L${round(x + dx)} ${round(y + dy)}A${r} ${r} 0 0 1 ${round(x - dx)} ${round(y - dy)}z${pivot}`,
  ];
}

export function icon(size, [margin, radius, ...numbers]) {
  const [post, arm] = mark(numbers);
  const side = size - 2 * margin;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}">
  <rect x="${margin}" y="${margin}" width="${side}" height="${side}" rx="${radius}" fill="${tileColor}"/>
  <path fill="${markColor}" d="${post}"/>
  <path fill="${markColor}" fill-rule="evenodd" d="${arm}"/>
</svg>
`;
}

/** The mark alone, in one color. */
export function bare(size, numbers, color) {
  const [post, arm] = mark(numbers);
  const hole = numbers.at(-1) ? ' fill-rule="evenodd"' : "";
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}" fill="${color}">
  <path d="${post}"/>
  <path${hole} d="${arm}"/>
</svg>
`;
}

/** An ICO file. Only the 256 pixel picture may be a PNG, older code reads the rest as bitmaps. */
function ico(pictures) {
  const entries = pictures.map(({ size, png, rgba }) => ({
    size,
    data: size === 256 ? png : bitmap(size, rgba),
  }));
  const header = Buffer.alloc(6 + 16 * entries.length);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(entries.length, 4);
  let offset = header.length;
  entries.forEach(({ size, data }, index) => {
    const at = 6 + 16 * index;
    header.writeUInt8(size % 256, at);
    header.writeUInt8(size % 256, at + 1);
    header.writeUInt16LE(1, at + 4);
    header.writeUInt16LE(32, at + 6);
    header.writeUInt32LE(data.length, at + 8);
    header.writeUInt32LE(offset, at + 12);
    offset += data.length;
  });
  return Buffer.concat([header, ...entries.map(({ data }) => data)]);
}

function bitmap(size, rgba) {
  const maskRow = Math.ceil(size / 32) * 4;
  const data = Buffer.alloc(40 + 4 * size * size + maskRow * size);
  data.writeUInt32LE(40, 0);
  data.writeInt32LE(size, 4);
  data.writeInt32LE(2 * size, 8);
  data.writeUInt16LE(1, 12);
  data.writeUInt16LE(32, 14);
  data.writeUInt32LE(data.length - 40, 20);
  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      const from = 4 * (y * size + x);
      const to = 40 + 4 * ((size - 1 - y) * size + x);
      data[to] = rgba[from + 2];
      data[to + 1] = rgba[from + 1];
      data[to + 2] = rgba[from];
      data[to + 3] = rgba[from + 3];
      if (rgba[from + 3] === 0) {
        data[40 + 4 * size * size + (size - 1 - y) * maskRow + (x >> 3)] |= 0x80 >> (x & 7);
      }
    }
  }
  return data;
}

/** An ICNS file, with the same entries that the Tauri command line writes. */
function icns(pictures) {
  const { 16: s16, 32: s32, 64: s64, 128: s128, 256: s256, 512: s512, 1024: s1024 } = pictures;
  const entries = [
    ["is32", colors(s16)],
    ["s8mk", alpha(s16)],
    ["il32", colors(s32)],
    ["l8mk", alpha(s32)],
    ["ic11", s32.png],
    ["ic12", s64.png],
    ["ic07", s128.png],
    ["ic13", s256.png],
    ["ic08", s256.png],
    ["ic14", s512.png],
    ["ic09", s512.png],
    ["ic10", s1024.png],
  ].map(([type, data]) => {
    const header = Buffer.alloc(8);
    header.write(type, "latin1");
    header.writeUInt32BE(8 + data.length, 4);
    return Buffer.concat([header, data]);
  });
  const header = Buffer.alloc(8);
  header.write("icns", "latin1");
  header.writeUInt32BE(8 + entries.reduce((sum, entry) => sum + entry.length, 0), 4);
  return Buffer.concat([header, ...entries]);
}

const channel = (rgba, index) => rgba.filter((_, at) => at % 4 === index);
const alpha = ({ rgba }) => Buffer.from(channel(rgba, 3));
const colors = ({ rgba }) => Buffer.concat([0, 1, 2].map((index) => pack(channel(rgba, index))));

/** Apple's packing: 0 to 127 copies 1 to 128 bytes, 128 to 255 repeats one byte 3 to 130 times. */
function pack(bytes) {
  const out = [];
  let copied = [];
  const flush = () => {
    if (copied.length > 0) out.push(copied.length - 1, ...copied);
    copied = [];
  };
  for (let at = 0; at < bytes.length; ) {
    let run = 1;
    while (run < 130 && bytes[at + run] === bytes[at]) run += 1;
    if (run >= 3) {
      flush();
      out.push(run + 125, bytes[at]);
      at += run;
    } else {
      copied.push(bytes[at]);
      if (copied.length === 128) flush();
      at += 1;
    }
  }
  flush();
  return Buffer.from(out);
}

async function draw(page, size, svg) {
  await page.setViewportSize({ width: size, height: size });
  await page.setContent(`<style>body{margin:0}svg{display:block;width:${size}px}</style>${svg}`);
  const png = await page.screenshot({ omitBackground: true });
  // Larger pictures go into the files as PNGs, so they need no pixels.
  if (size > 96) return { size, png };
  const rgba = await page.evaluate(async (source) => {
    const image = new Image();
    image.src = source;
    await image.decode();
    const canvas = new OffscreenCanvas(image.width, image.height);
    const context = canvas.getContext("2d", { willReadFrequently: true });
    context.drawImage(image, 0, 0);
    return [...context.getImageData(0, 0, image.width, image.height).data];
  }, `data:image/png;base64,${png.toString("base64")}`);
  return { size, png, rgba };
}

async function main() {
  const require = createRequire(new URL("../../ui/package.json", import.meta.url));
  const browser = await require("@playwright/test").chromium.launch();
  const page = await browser.newPage();
  const drawAll = async (table, picture) => {
    const pictures = {};
    for (const [size, numbers] of Object.entries(table)) {
      pictures[size] = await draw(page, Number(size), picture(Number(size), numbers));
    }
    return pictures;
  };
  const black = (size, numbers) => bare(size, numbers, "#000");
  const macPictures = await drawAll(mac, icon);
  const windowsPictures = await drawAll(windows, icon);
  const trayPictures = await drawAll(tray, black);
  const menuBarPictures = await drawAll({ 36: menuBar[36] }, black);
  await browser.close();

  const save = (name, data) => writeFileSync(new URL(name, import.meta.url), data);
  save("icon.svg", icon(1024, mac[1024]));
  save("32x32.png", macPictures[32].png);
  save("128x128.png", macPictures[128].png);
  save("128x128@2x.png", macPictures[256].png);
  save("icon.icns", icns(macPictures));
  // Tauri shows the first picture of the file in development, so 32 comes first.
  const { 32: first, ...others } = windowsPictures;
  save("icon.ico", ico([first, ...Object.values(others)]));
  for (const { size, png } of Object.values(trayPictures)) save(`tray-${size}.png`, png);
  save("menu-bar-36.png", menuBarPictures[36].png);

  const saveDrawing = (name, data) => save(`../../ui/src/art/${name}`, data);
  saveDrawing("icon.svg", bare(1024, inside[1024], "var(--sneck-line)"));
  saveDrawing("icon-32.svg", bare(32, inside[32], "var(--sneck-line)"));
  saveDrawing("menu-bar-18.svg", bare(18, menuBar[18], "var(--sneck-text)"));
  saveDrawing("tray-16.svg", bare(16, tray[16], "var(--sneck-text)"));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main();
