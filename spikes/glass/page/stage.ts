// What lies behind the glass. Everything is painted here from numbers, so there
// is no picture of anybody in the repository.
import "./stage.css";
import { finish } from "./done";

const names = ["white", "black", "gray", "edge", "bright", "dark", "text"] as const;
export type Scene = (typeof names)[number];

declare global {
  var stage: { show(scene: Scene, order: number): void };
}

type Color = readonly [number, number, number];

/** The same random numbers in every run. */
function random(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4_294_967_296;
  };
}

function hash(x: number, y: number): number {
  let value = Math.imul(x, 374_761_393) + Math.imul(y, 668_265_263);
  value = Math.imul(value ^ (value >>> 13), 1_274_126_177);
  return ((value ^ (value >>> 16)) >>> 0) / 4_294_967_296;
}

const mix = (from: number, to: number, share: number) => from + (to - from) * share;
const smooth = (share: number) => share * share * (3 - 2 * share);
const clamp = (share: number) => Math.min(1, Math.max(0, share));

function noise(x: number, y: number): number {
  const left = Math.floor(x);
  const top = Math.floor(y);
  const across = smooth(x - left);
  const down = smooth(y - top);
  return mix(
    mix(hash(left, top), hash(left + 1, top), across),
    mix(hash(left, top + 1), hash(left + 1, top + 1), across),
    down,
  );
}

/** Noise in several sizes on top of each other, like clouds and mountains. */
function clouds(x: number, y: number, layers: number): number {
  let sum = 0;
  let strength = 0.5;
  for (let layer = 0; layer < layers; layer += 1) {
    sum += strength * noise(x * 2 ** layer, y * 2 ** layer);
    strength /= 2;
  }
  return sum / (1 - 0.5 ** layers);
}

const blend = (from: Color, to: Color, share: number): Color => [
  mix(from[0], to[0], share),
  mix(from[1], to[1], share),
  mix(from[2], to[2], share),
];

type Painter = (pen: CanvasRenderingContext2D, width: number, height: number) => void;

/** Asks for the color of every pixel. Places run from 0 to 1 downward, and by
 * the same measure across. */
function pixels(color: (x: number, y: number) => Color): Painter {
  return (pen, width, height) => {
    const image = pen.createImageData(width, height);
    for (let row = 0, at = 0; row < height; row += 1) {
      for (let column = 0; column < width; column += 1, at += 4) {
        const [red, green, blue] = color(column / height, row / height);
        image.data[at] = red;
        image.data[at + 1] = green;
        image.data[at + 2] = blue;
        image.data[at + 3] = 255;
      }
    }
    pen.putImageData(image, 0, 0);
  };
}

/** A clear day: sky, clouds, four rows of mountains, a lake and a meadow. */
const bright: Painter = (pen, width, height) => {
  const ranges = [
    { base: 0.46, rise: 0.2, size: 1.7, color: [148, 178, 206] },
    { base: 0.52, rise: 0.18, size: 2.6, color: [104, 142, 170] },
    { base: 0.58, rise: 0.14, size: 4, color: [66, 112, 116] },
    { base: 0.63, rise: 0.1, size: 7, color: [44, 92, 62] },
  ] as const;
  const land = (x: number, y: number): Color => {
    for (const [index, { base, rise, size, color }] of [...ranges.entries()].reverse()) {
      const top = base - rise * (clouds(x * size + index * 17, index * 9.1, 5) - 0.35);
      if (y < top) continue;
      const grain = clouds(x * 40, y * 40 + index * 31, 3) - 0.5;
      const snow = index < 2 && y < top + 0.03 * clouds(x * 30, 5, 2) ? 0.75 : 0;
      const lit = blend(color, [255, 255, 255], snow);
      return [lit[0] + grain * 36, lit[1] + grain * 40, lit[2] + grain * 30];
    }
    const sky = blend([38, 112, 206], [206, 232, 250], clamp(y / 0.5));
    const cloud = clamp((clouds(x * 2.4, y * 5, 6) - 0.5) * 4);
    const sun = Math.exp(-((x - 1.35) ** 2 + (y - 0.14) ** 2) * 60);
    return blend(blend(sky, [255, 255, 255], cloud), [255, 247, 214], clamp(sun * 1.4));
  };
  pixels((x, y) => {
    if (y < 0.64) return land(x, y);
    if (y < 0.78) {
      const wave = (noise(x * 14, y * 160) - 0.5) * 0.012;
      return blend(land(x + wave, 1.28 - y), [24, 96, 142], 0.3);
    }
    const near = clamp((y - 0.78) / 0.22);
    const grass = clouds(x * 90, y * 60, 3);
    return blend([92, 156, 58], [28, 84, 26], clamp(grass * 1.3 - near * 0.2));
  })(pen, width, height);
  const next = random(7);
  const petals = ["#e5322d", "#ffd21f", "#ffffff", "#f08a24", "#d94f9a"];
  for (let count = 0; count < 1400; count += 1) {
    const near = next() ** 1.6;
    pen.fillStyle = petals[Math.floor(next() * petals.length)] ?? "#ffffff";
    pen.beginPath();
    pen.arc(next() * width, (0.79 + near * 0.21) * height, (0.0012 + near * 0.007) * height, 0, 7);
    pen.fill();
  }
};

/** A city at night, with lights on the water. */
const dark: Painter = (pen, width, height) => {
  pixels((x, y) => {
    const sky = blend([4, 7, 18], [30, 40, 66], clamp(y / 0.62) ** 2);
    const haze = clamp((clouds(x * 2, y * 4 + 40, 5) - 0.52) * 2.2);
    return blend(sky, [58, 66, 92], haze * 0.5);
  })(pen, width, height);
  const next = random(11);
  for (let count = 0; count < 500; count += 1) {
    pen.fillStyle = `rgb(230 236 255 / ${next() * 70 + 10}%)`;
    pen.fillRect(next() * width, next() ** 1.5 * height * 0.5, 2, 2);
  }
  const shore = 0.72 * height;
  const lamps = ["#ffd9a0", "#ffb45e", "#fff4dc", "#9fd0ff", "#ff6b4a", "#6fe3c4"];
  for (const [shade, tallest] of [
    ["#131a2b", 0.44],
    ["#0a0e1a", 0.3],
  ] as const) {
    for (let left = 0; left < width; ) {
      const wide = (0.03 + next() * 0.06) * height;
      const tall = (0.07 + next() ** 2 * tallest) * height;
      pen.fillStyle = shade;
      pen.fillRect(left, shore - tall, wide, tall);
      const lamp = lamps[Math.floor(next() * lamps.length)] ?? "#ffffff";
      const step = 0.013 * height;
      for (let y = shore - tall + step; y < shore - step; y += step) {
        for (let x = left + step / 2; x < left + wide - step; x += step) {
          if (next() > 0.36) continue;
          pen.globalAlpha = 0.4 + next() * 0.6;
          pen.fillStyle = lamp;
          pen.fillRect(x, y, step * 0.5, step * 0.55);
        }
      }
      pen.globalAlpha = 1;
      left += wide + next() * 0.01 * height;
    }
  }
  // The water mirrors what stands above it, stretched and dimmer.
  pen.save();
  pen.translate(0, shore * 2);
  pen.scale(1, -1);
  pen.globalAlpha = 0.5;
  pen.filter = `blur(${0.004 * height}px)`;
  pen.drawImage(pen.canvas, 0, shore - (height - shore), width, height - shore, 0, shore - (height - shore), width, height - shore);
  pen.restore();
  for (let count = 0; count < 40; count += 1) {
    const x = next() * width;
    const light = pen.createRadialGradient(x, shore, 0, x, shore, 0.05 * height);
    light.addColorStop(0, `${lamps[count % lamps.length]}cc`);
    light.addColorStop(1, "transparent");
    pen.fillStyle = light;
    pen.fillRect(x - 0.05 * height, shore - 0.05 * height, 0.1 * height, 0.1 * height);
  }
};

const sentences = [
  "A latch has to do one thing well: it keeps a door shut until somebody lifts it.",
  "The bar slides across the gap and rests in a notch on the other side.",
  "Old ones are made of wood, and a string through a hole opens them from outside.",
  "Pull the string in at night and the door stays closed to everybody.",
  "Iron ones came later, with a thumb plate that pushes the bar up.",
  "They are still sold today, because there is little about them to improve.",
];

/** A page of black text on white beside a dark window with code, so that there
 * are sharp edges in both directions. */
const text: Painter = (pen, width, height) => {
  const unit = height / 60;
  const border = Math.round(width * 0.54);
  pen.fillStyle = "#ffffff";
  pen.fillRect(0, 0, width, height);
  pen.fillStyle = "#000000";
  pen.font = `600 ${unit * 2}px system-ui, sans-serif`;
  pen.fillText("About latches", unit * 4, unit * 4);
  pen.font = `${unit}px system-ui, sans-serif`;
  for (let line = 0; line < 34; line += 1) {
    const words = [0, 1].map((more) => sentences[(line + more) % sentences.length]).join(" ");
    pen.fillText(words, unit * 4, unit * (7 + line * 1.6), border - unit * 6);
  }
  pen.fillStyle = "#101418";
  pen.fillRect(border, 0, width - border, height);
  pen.font = `${unit}px ui-monospace, monospace`;
  const code = ["#ff7b72", "#d2a8ff", "#79c0ff", "#a5d6a7", "#ffffff", "#ffa657"];
  const next = random(3);
  for (let line = 0; line < 38; line += 1) {
    let left = border + unit * (2 + (line % 4) * 1.5);
    for (let word = 0; word < 6; word += 1) {
      const letters = "lift(bar)=>gap.open;".slice(0, 3 + Math.floor(next() * 14));
      pen.fillStyle = code[Math.floor(next() * code.length)] ?? "#ffffff";
      pen.fillText(letters, left, unit * (3 + line * 1.5));
      left += unit * 0.62 * (letters.length + 1);
    }
  }
  for (const [index, color] of ["#d7263d", "#f2b705", "#1b998b", "#2e5bff"].entries()) {
    pen.fillStyle = color;
    pen.fillRect(border - unit * (22 - index * 5), unit * 46, unit * 4, unit * 8);
  }
};

const flat =
  (color: string): Painter =>
  (pen, width, height) => {
    pen.fillStyle = color;
    pen.fillRect(0, 0, width, height);
  };

const painters: Record<Scene, Painter> = {
  white: flat("#ffffff"),
  black: flat("#000000"),
  gray: flat("#808080"),
  /** Black on the left and white on the right, to see how wide the blur is. */
  edge: (pen, width, height) => {
    flat("#000000")(pen, width, height);
    pen.fillStyle = "#ffffff";
    pen.fillRect(width / 2, 0, width / 2, height);
  },
  bright,
  dark,
  text,
};

const canvases = new Map<Scene, HTMLCanvasElement>();

function canvasOf(scene: Scene): HTMLCanvasElement {
  const ready = canvases.get(scene);
  if (ready) return ready;
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(innerWidth * devicePixelRatio);
  canvas.height = Math.round(innerHeight * devicePixelRatio);
  const pen = canvas.getContext("2d");
  if (!pen) throw new Error("There is no canvas here");
  painters[scene](pen, canvas.width, canvas.height);
  canvases.set(scene, canvas);
  document.body.append(canvas);
  return canvas;
}

globalThis.stage = {
  show(scene, order) {
    const wanted = canvasOf(scene);
    for (const canvas of canvases.values()) canvas.hidden = canvas !== wanted;
    void finish(order);
  },
};
