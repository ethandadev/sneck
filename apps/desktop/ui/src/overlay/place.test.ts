import type { OverlayRequest } from "@sneck/contracts";
import { expect, test } from "vitest";
import { crossingPlace, progress } from "./place";

const request = (motion: OverlayRequest["motion"], length_ms = 4000) =>
  ({ length_ms, motion }) as OverlayRequest;

test("a crossing starts and ends just outside the screen", () => {
  const smooth = request({ kind: "smooth" });
  expect(crossingPlace(progress(smooth, 0), 1000, 240)).toBe(-240);
  expect(crossingPlace(progress(smooth, 4000), 1000, 240)).toBe(1000);
  expect(progress(smooth, 1000)).toBe(0.25);
});

test("time outside of the length does not count", () => {
  expect(progress(request({ kind: "smooth" }), -5)).toBe(0);
  expect(progress(request({ kind: "smooth" }), 90_000)).toBe(1);
  expect(progress(request({ kind: "smooth" }, 0), 10)).toBe(1);
});

test("steps stay where they are until the next one", () => {
  const steps = request({ kind: "steps", every_ms: 1000 });
  expect([0, 999, 1000, 2500].map((at) => progress(steps, at))).toEqual([0, 0, 0.25, 0.5]);
});

test("without motion it stands in the middle", () => {
  expect(progress(request({ kind: "still" }), 0)).toBe(0.5);
  expect(progress(request({ kind: "still" }), 3000)).toBe(0.5);
});
