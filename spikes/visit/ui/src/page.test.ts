// The page that the test app opens in the browser. In full screen it covers the app,
// so it has to say by itself when the test is over.
import { afterEach, expect, test, vi } from "vitest";

import page from "../../src/reader/page.html?raw";

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test("the page says that the test is over once nobody answers", async () => {
  vi.useFakeTimers();
  let there = true;
  const sent: string[] = [];
  vi.stubGlobal("fetch", (path: string, options?: { body: string }) => {
    sent.push(options ? `${path}: ${options.body}` : path);
    return there ? Promise.resolve() : Promise.reject(new TypeError("nobody answers"));
  });
  const filled = page.replace("{heading}", "Click into this field").replace("{over}", "It is over");
  const parsed = new DOMParser().parseFromString(filled, "text/html");
  document.body.replaceWith(document.adoptNode(parsed.body));
  const heading = document.getElementById("heading")!;
  const field = document.getElementById("field") as HTMLTextAreaElement;

  // @ts-expect-error It is a plain script without types.
  await import("../../src/reader/page.js");
  field.value = "sneck-bcdf-001 ";
  field.dispatchEvent(new Event("input"));
  await vi.advanceTimersByTimeAsync(10_000);
  expect(sent).toContain("text: sneck-bcdf-001 ");
  expect(sent.filter((path) => path === "here")).toHaveLength(5);
  expect(heading.textContent).toBe("Click into this field");

  there = false;
  await vi.advanceTimersByTimeAsync(2_000);
  expect(heading.textContent).toBe("It is over");
  expect(field.readOnly).toBe(true);
  const asked = sent.length;
  await vi.advanceTimersByTimeAsync(10_000);
  expect(sent).toHaveLength(asked);
});
