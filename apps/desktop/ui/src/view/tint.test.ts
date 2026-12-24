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

  test("something that is no color gets the usual one", () => {
    const tint = { kind: "exact", light: "url(x)", dark: null } as never;
    expect(tintColor(tint, "light")).toBe("var(--sneck-text)");
  });
});
