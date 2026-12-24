import { readFileSync } from "node:fs";
import { describe, expect, test } from "vitest";
import { contrast, luminance, readHex, type Rgb } from "../style/contrast";
import { LIMITS, tintColor } from "./tint";

const css = readFileSync(`${process.cwd()}/src/style/tokens.css`, "utf8");
/** Every ground a text of a tint can stand on, in the order light and dark. */
const grounds = ["inside", "hover", "menu"].map((name) => {
  const found = new RegExp(`--sneck-ground-${name}: light-dark\\((#\\w{6}), (#\\w{6})\\)`).exec(css);
  return [found?.[1] ?? "", found?.[2] ?? ""];
});

describe("a color that an extension asks for", () => {
  test.each(["light", "dark"] as const)("can be read on every ground, %s", (theme) => {
    const at = theme === "light" ? 0 : 1;
    for (let red = 0; red <= 255; red += 51) {
      for (let green = 0; green <= 255; green += 51) {
        for (let blue = 0; blue <= 255; blue += 51) {
          const hex = `#${[red, green, blue].map((one) => one.toString(16).padStart(2, "0")).join("")}`;
          const color = tintColor({ kind: "exact", light: hex, dark: null } as never, theme);
          for (const ground of grounds) {
            expect(contrast(color, ground[at] as string), `${hex} on ${ground[at]}`).toBeGreaterThanOrEqual(4.5);
          }
        }
      }
    }
  });

  test("the limits fit the grounds", () => {
    for (const ground of grounds) {
      const [light, dark] = ground.map((hex) => luminance(readHex(hex) as Rgb)) as [number, number];
      expect((light + 0.05) / (LIMITS.light + 0.05)).toBeGreaterThanOrEqual(4.5);
      expect((LIMITS.dark + 0.05) / (dark + 0.05)).toBeGreaterThanOrEqual(4.5);
    }
  });

  const exact = (light: string, dark: string | null = null) =>
    ({ kind: "exact", light, dark }) as never;

  test.each(["light", "dark"] as const)("keeps what it can of its transparency, %s", (theme) => {
    const at = theme === "light" ? 0 : 1;
    for (const color of ["#000000", "#ffffff", "#0040a0", "#ffcc00", "#7f7f7f"]) {
      for (let part = 0; part <= 255; part += 15) {
        const asked = `${color}${part.toString(16).padStart(2, "0")}`;
        const drawn = tintColor(exact(asked), theme);
        const opacity = drawn.length > 7 ? Number.parseInt(drawn.slice(7), 16) : 255;
        expect(opacity, asked).toBeGreaterThanOrEqual(part);
        for (const ground of grounds) {
          const mixed = [1, 3, 5].map((place) => {
            const one = (hex: string) => Number.parseInt(hex.slice(place, place + 2), 16);
            const below = one(ground[at] as string);
            const value = Math.round(below + ((one(drawn) - below) * opacity) / 255);
            return value.toString(16).padStart(2, "0");
          });
          const result = contrast(`#${mixed.join("")}`, ground[at] as string);
          expect(result, `${asked} on ${ground[at]}`).toBeGreaterThanOrEqual(4.5);
        }
      }
    }
  });

  test("a color that can be read as it is stays as it is", () => {
    expect(tintColor(exact("#081113cc"), "light")).toBe("#081113cc");
    expect(tintColor(exact("#081113", "#ecf2f4d0"), "dark")).toBe("#ecf2f4d0");
    expect(tintColor(exact("#081113ff"), "light")).toBe("#081113");
  });

  test("something that is no color gets the usual one", () => {
    const tint = { kind: "exact", light: "url(x)", dark: null } as never;
    expect(tintColor(tint, "light")).toBe("var(--sneck-text)");
  });
});
