// Draws the packaged icon at every size and packs icon.ico and icon.icns.
// Run it after changing a number here:
//   node apps/desktop/src-tauri/icons/make.mjs
//
// The mark is the same as apps/desktop/ui/src/art/icon.svg, but every size has
// its own numbers, so that each upright edge falls on a whole pixel.
//
// Mac: Apple's tile is 824 wide on a 1024 canvas, and macOS 26 fits its own mask
// to it. Windows: Microsoft's grid gives a square tile 42 of 48 and a radius of 2.

import { writeFileSync } from "node:fs";
import { createRequire } from "node:module";

const { chromium } = createRequire(new URL("../../ui/package.json", import.meta.url))(
  "@playwright/test",
);

const tileColor = "#1A282B";
const markColor = "#ECF2F4";

// size: [tile margin, tile radius, left, arm end, post left, post right, top,
//        gap top, gap bottom, bottom, hole radius]
const mac = {
  16: [1, 3.5, 3, 10, 11, 13, 3, 6, 10, 13, 0],
  32: [3, 6.5, 7, 19, 20, 24, 7, 13, 19, 25, 0],
  64: [6, 13, 15, 38, 40, 48, 15, 26, 38, 49, 2],
  128: [13, 25, 29, 77, 81, 97, 29, 52, 76, 99, 4],
  256: [25, 50, 58, 154, 162, 194, 58, 104, 152, 198, 9],
  512: [50, 100, 116, 308, 324, 388, 116, 208, 304, 396, 18],
  1024: [100, 200, 232, 616, 648, 776, 232, 416, 608, 792, 36],
};
const windows = {
  16: [1, 1, 3, 10, 11, 13, 3, 6, 10, 13, 0],
  20: [1, 1, 3, 12, 13, 16, 3, 8, 12, 17, 0],
  24: [2, 1, 4, 14, 15, 19, 4, 9, 14, 19, 0],
  30: [2, 1, 6, 18, 19, 23, 5, 12, 18, 25, 0],
  32: [2, 1.5, 6, 19, 20, 25, 6, 13, 19, 26, 0],
  36: [2, 1.5, 6, 21, 23, 28, 7, 15, 21, 29, 0],
  40: [3, 1.5, 7, 24, 26, 32, 7, 16, 24, 33, 1.5],
  48: [3, 2, 9, 29, 31, 38, 9, 19, 29, 39, 1.5],
  60: [4, 2.5, 11, 36, 38, 47, 11, 24, 36, 49, 2],
  64: [4, 2.5, 12, 39, 41, 50, 12, 26, 38, 52, 2],
  72: [4, 3, 13, 43, 46, 56, 13, 29, 43, 59, 2.5],
  80: [5, 3.5, 15, 48, 51, 63, 15, 32, 48, 65, 3],
  96: [6, 4, 18, 58, 62, 76, 17, 38, 58, 79, 3.5],
  256: [16, 10.5, 47, 155, 164, 201, 47, 101, 155, 209, 10],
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

async function draw(page, size, numbers) {
  await page.setViewportSize({ width: size, height: size });
  await page.setContent(
    `<style>body{margin:0}svg{display:block;width:${size}px}</style>${icon(size, numbers)}`,
  );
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

const browser = await chromium.launch();
const page = await browser.newPage();
const macPictures = {};
for (const [size, numbers] of Object.entries(mac)) {
  macPictures[size] = await draw(page, Number(size), numbers);
}
const windowsPictures = [];
for (const [size, numbers] of Object.entries(windows)) {
  windowsPictures.push(await draw(page, Number(size), numbers));
}
await browser.close();

// Tauri shows the first picture of the file in development, so 32 comes first.
windowsPictures.sort((a, b) => (b.size === 32) - (a.size === 32) || a.size - b.size);

const save = (name, data) => writeFileSync(new URL(name, import.meta.url), data);
save("icon.svg", icon(1024, mac[1024]));
save("32x32.png", macPictures[32].png);
save("128x128.png", macPictures[128].png);
save("128x128@2x.png", macPictures[256].png);
save("icon.icns", icns(macPictures));
save("icon.ico", ico(windowsPictures));
