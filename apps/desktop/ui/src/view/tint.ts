import type { Hue, Theme, Tint } from "@sneck/contracts";
import { luminance, readHex, type Rgb } from "../style/contrast";

/** The brightest a text may be on the light grounds and the darkest on the dark
 * ones, for a contrast of 4.5. A test compares them with tokens.css. */
export const LIMITS: Record<Theme, number> = { light: 0.146, dark: 0.344 };

/** What a tint is called in a style. An exact color is moved toward black or
 * white until it can be read, and loses as much of its transparency as that
 * takes. */
export function tintColor(tint: Tint, theme: Theme): string {
  if (tint.kind === "named") return hueColor(tint.hue);
  const asked = theme === "dark" ? (tint.dark ?? tint.light) : tint.light;
  const color = readHex(asked.slice(0, 7));
  if (!color) return hueColor("primary");
  const solid = readable(color, theme);
  const part = asked.length > 7 ? Number.parseInt(asked.slice(7), 16) / 255 : 1;
  return toHex([...solid, ...opacityFor(solid, part, theme)]);
}

function hueColor(hue: Hue): string {
  if (hue === "primary") return "var(--sneck-text)";
  if (hue === "secondary") return "var(--sneck-text-secondary)";
  return `var(--sneck-hue-${hue})`;
}

function fits(color: Rgb, theme: Theme): boolean {
  const limit = LIMITS[theme];
  return theme === "light" ? luminance(color) <= limit : luminance(color) >= limit;
}

/** The opacity from the asked one up with which the color can still be read, or
 * nothing where it has to be solid. No ground is lighter than white and none is
 * darker than black, so what can be read there can be read on all of them. */
function opacityFor(color: Rgb, asked: number, theme: Theme): number[] {
  const ground = theme === "light" ? 1 : 0;
  for (let part = Math.round(asked * 255); part < 255; part += 1) {
    const mixed = color.map((value) => ground + (value - ground) * (part / 255));
    if (fits(mixed as unknown as Rgb, theme)) return [part / 255];
  }
  return [];
}

function readable(color: Rgb, theme: Theme): Rgb {
  const goal = theme === "light" ? 0 : 1;
  const mixed = (part: number): Rgb =>
    color.map((value) => value + (goal - value) * part) as unknown as Rgb;
  for (let step = 0; step < 20; step += 1) {
    const next = mixed(step / 20);
    if (fits(next, theme)) return next;
  }
  return [goal, goal, goal];
}

function toHex(parts: readonly number[]): string {
  const digits = parts.map((value) =>
    Math.round(value * 255)
      .toString(16)
      .padStart(2, "0"),
  );
  return `#${digits.join("")}`;
}
