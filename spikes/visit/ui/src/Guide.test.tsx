import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";

import type { Card, View } from "./bridge";
import { Guide } from "./Guide";

const card: Card = {
  title: "Paste into the browser",
  text: ["Opens a test page."],
  steps: ["Click into the field."],
  changes: "It uses the clipboard.",
  note: null,
  exact: null,
  buttons: [
    { press: "start", label: "Start" },
    { press: "skip", label: "Skip" },
  ],
  progress: null,
};

const view: View = {
  system: "macos",
  build: "0.0.1",
  tests: [
    { test: "programs", name: "Bundled programs", verdict: "pass", tries: 1 },
    { test: "browser", name: "Paste, browser", verdict: null, tries: 0 },
    { test: "terminal", name: "Paste, terminal", verdict: "notProved", tries: 2 },
  ],
  open: true,
  current: "browser",
  card,
};

const calls: [string, unknown][] = [];

function open(card: Partial<Card> = {}, choose = true) {
  mockIPC(
    (command, payload) => {
      calls.push([command, payload]);
      if (command === "view") return { ...view, open: choose, card: { ...view.card, ...card } };
      if (command === "copy_exact") return true;
      return undefined;
    },
    { shouldMockEvents: true },
  );
  render(<Guide />);
}

beforeEach(() => {
  calls.length = 0;
  mockWindows("guide");
});
afterEach(cleanup);

test("a page says what happens and puts the focus on the first button", async () => {
  open();
  const start = await screen.findByRole("button", { name: "Start" });
  expect(document.activeElement).toBe(start);
  screen.getByRole("heading", { name: card.title });
  screen.getByText(/It uses the clipboard/);

  fireEvent.click(start);
  expect(calls).toContainEqual(["answer", { answer: { button: "start" } }]);
});

test("the list says in words how each test went and lets you choose one", async () => {
  open();
  const done = await screen.findByRole("button", { name: "Bundled programs, Passed" });
  const current = screen.getByRole("button", { name: "Paste, browser, Open" });
  expect(current.getAttribute("aria-current")).toBe("step");
  screen.getByRole("button", { name: "Paste, terminal, Not proved, try 2" });

  fireEvent.click(done);
  expect(calls).toContainEqual(["answer", { answer: { test: "programs" } }]);
});

test("during a test the list is closed and says why", async () => {
  open({}, false);
  const other = await screen.findByRole("button", { name: "Bundled programs, Passed" });
  expect(other).toHaveProperty("disabled", true);
  screen.getByText("You can choose another test when this one is over.");
});

test("a question has no answer that Enter would give", async () => {
  open({ buttons: [{ press: "yes", label: "Yes" }, { press: "no", label: "No" }] });
  const title = await screen.findByRole("heading", { name: card.title });
  expect(document.activeElement).toBe(title);
});

test("without a button the title has the focus", async () => {
  open({ buttons: [], progress: [18, 50] });
  const title = await screen.findByRole("heading", { name: card.title });
  expect(document.activeElement).toBe(title);
  screen.getByText("18 of 50");
});

test("cleaning up on the last page keeps the focus on it", async () => {
  const last = { title: "Copy the result into the chat", exact: "Sneck visit, build 0.0.1" };
  open({ ...last, buttons: [{ press: "cleanUp", label: "Clean up" }] });
  const cleanUp = await screen.findByRole("button", { name: "Clean up" });
  cleanUp.focus();

  const note: Card["note"] = { tone: "success", text: "Cleaned up." };
  const cleaned = { ...view, card: { ...card, ...last, note, buttons: [] } };
  await act(() => emit("view", cleaned));
  await screen.findByText("Cleaned up.");
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Copy" }));
});

test("a page that only counts up leaves the focus where it is", async () => {
  open({ progress: [18, 50] });
  const skip = await screen.findByRole("button", { name: "Skip" });
  skip.focus();
  await act(() => emit("view", { ...view, card: { ...card, progress: [19, 50] } }));
  await screen.findByText("19 of 50");
  expect(document.activeElement).toBe(skip);
});

test("the result can be copied, and the page says that it was", async () => {
  open({ exact: "Sneck visit, build 0.0.1" });
  const copy = await screen.findByRole("button", { name: "Copy" });
  expect(document.activeElement).toBe(copy);
  fireEvent.click(copy);
  await screen.findByText("Copied");
});
