import type { Hue, Theme, Tint } from "@sneck/contracts";
import { luminance, readHex, type Rgb } from "../style/contrast";

/** The brightest a text may be on the light grounds and the darkest on the dark
 * ones, for a contrast of 4.5. A test compares them with tokens.css. */
export const LIMITS: Record<Theme, number> = { light: 0.146, dark: 0.344 };

/** What a tint is called in a style. An exact color is moved toward black or
 * white until it can be read. */
export function tintColor(tint: Tint, theme: Theme): string {
  if (tint.kind === "named") return hueColor(tint.hue);
  const asked = theme === "dark" ? (tint.dark ?? tint.light) : tint.light;
  const color = readHex(asked.slice(0, 7));
  return color ? toHex(readable(color, theme)) : hueColor("primary");
}

function hueColor(hue: Hue): string {
  if (hue === "primary") return "var(--sneck-text)";
  if (hue === "secondary") return "var(--sneck-text-secondary)";
  return `var(--sneck-hue-${hue})`;
}

function readable(color: Rgb, theme: Theme): Rgb {
  const limit = LIMITS[theme];
  const goal = theme === "light" ? 0 : 1;
  const fits = (one: Rgb) =>
    theme === "light" ? luminance(one) <= limit : luminance(one) >= limit;
  const mixed = (part: number): Rgb =>
    color.map((value) => value + (goal - value) * part) as unknown as Rgb;
  for (let step = 0; step < 20; step += 1) {
    const next = mixed(step / 20);
    if (fits(next)) return next;
  }
  return [goal, goal, goal];
}

function toHex(color: Rgb): string {
  const parts = color.map((value) =>
    Math.round(value * 255)
      .toString(16)
      .padStart(2, "0"),
  );
  return `#${parts.join("")}`;
}
