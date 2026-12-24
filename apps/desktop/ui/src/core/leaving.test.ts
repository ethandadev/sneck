// @vitest-environment jsdom
import { afterEach, describe, expect, test, vi } from "vitest";
import { settleLeaving, whenLeaving } from "./leaving";

const send = (name: string) => window.dispatchEvent(new Event(name));

describe("leaving a field", () => {
  afterEach(() => {
    send("pointerup");
    settleLeaving();
    vi.useRealTimers();
  });

  test("counts at once without a press", () => {
    const said = vi.fn();
    whenLeaving(said);
    expect(said).toHaveBeenCalledTimes(1);
  });

  test.each(["pointerup", "pointercancel"])("waits for the end of a press, %s", (end) => {
    vi.useFakeTimers();
    const said = vi.fn();
    send("pointerdown");
    whenLeaving(said);
    send(end);
    // The click comes after this and has to find everything in its place.
    expect(said).not.toHaveBeenCalled();
    vi.runAllTimers();
    expect(said).toHaveBeenCalledTimes(1);
  });

  test("counts right away for whatever needs the values, and only once", () => {
    vi.useFakeTimers();
    const said = vi.fn();
    send("pointerdown");
    whenLeaving(said);
    settleLeaving();
    expect(said).toHaveBeenCalledTimes(1);
    send("pointerup");
    vi.runAllTimers();
    expect(said).toHaveBeenCalledTimes(1);
  });
});
