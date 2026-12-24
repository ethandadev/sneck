// What the app and its windows say to each other. The Rust side is in
// src/app.rs and src/guide.rs.
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

export type Verdict = "pass" | "fail" | "notProved" | "info" | "skipped" | "notRun";

export interface Card {
  title: string;
  text: string[];
  steps: string[];
  changes: string | null;
  note: { tone: "success" | "warning" | "danger"; text: string } | null;
  exact: string | null;
  buttons: { press: string; label: string }[];
  progress: [done: number, total: number] | null;
}

export interface View {
  system: "macos" | "windows" | "other";
  build: string;
  tests: { test: string; name: string; verdict: Verdict | null; tries: number }[];
  open: boolean;
  current: string | null;
  card: Card;
}

interface Events {
  view: View;
  opened: { round: number };
  measure: null;
}

/** Calls `react` for each event until the returned function is called. */
export function on<Name extends keyof Events>(name: Name, react: (event: Events[Name]) => void) {
  const stop = getCurrentWebviewWindow().listen<Events[Name]>(name, (event) => react(event.payload));
  return {
    listening: stop,
    stop: () => void stop.then((end) => end()),
  };
}

export const app = {
  ready: () => invoke("ready"),
  view: () => invoke<View | null>("view"),
  press: (button: string) => invoke("answer", { answer: { button } }),
  choose: (test: string) => invoke("answer", { answer: { test } }),
  copyExact: () => invoke<boolean>("copy_exact"),
  drawn: (round: number) => invoke("drawn", { round }),
  typed: (round: number, text: string) => invoke("typed", { round, text }),
  entered: (round: number) => invoke("entered", { round }),
  clicked: (x: number, y: number) => invoke("clicked", { x, y }),
  overlay: (report: {
    width: number;
    height: number;
    ratio: number;
    reduced: boolean;
    moves: boolean;
  }) => invoke("overlay", { report }),
};
