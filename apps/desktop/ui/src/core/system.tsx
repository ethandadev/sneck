import type { Look, System } from "@sneck/contracts";
import { createContext, type ReactNode, use, useSyncExternalStore } from "react";
import type { Peer } from "./peer";

export interface Surroundings {
  system: System;
  /** Decides how the system calls a permission. */
  version: readonly [number, number];
}

/** What the window assumes until the launcher says it. */
let surroundings: Surroundings = /Mac/.test(navigator.userAgent)
  ? { system: "macos", version: [26, 5] }
  : { system: "windows", version: [10, 0] };
const watchers = new Set<() => void>();

/** Takes from the launcher which system this is and what everything looks like.
 * Every window does this, because each hears it on its own channel. */
export function followLauncher(peer: Peer): void {
  peer.on("window.shown", ({ system, system_version, look }) => {
    surroundings = { system, version: system_version };
    applyLook(look);
    for (const watcher of [...watchers]) watcher();
  });
  peer.on("window.look-changed", ({ look }) => applyLook(look));
}

const SurroundingsContext = createContext<Surroundings>({ system: "macos", version: [26, 5] });

/** Hands all parts of a window what the launcher said about the system. */
export function Surrounded({ children }: { children: ReactNode }) {
  const now = useSyncExternalStore(
    (watcher) => {
      watchers.add(watcher);
      return () => watchers.delete(watcher);
    },
    () => surroundings,
  );
  return <SurroundingsContext value={now}>{children}</SurroundingsContext>;
}

export function useSurroundings(): Surroundings {
  return use(SurroundingsContext);
}

/** What the launcher said last. */
let given: Look | undefined;

/** Passes the look on to the styles. Without one the system decides, which is
 * what a window shows before the launcher has said anything. */
function applyLook(look?: Look): void {
  given = look ?? given;
  const root = document.documentElement;
  const prefers = (query: string) => window.matchMedia(query).matches;
  const dark = given ? given.theme === "dark" : prefers("(prefers-color-scheme: dark)");
  const calm = given?.reduced_motion ?? prefers("(prefers-reduced-motion: reduce)");
  const contrast = given?.more_contrast ?? prefers("(prefers-contrast: more)");
  root.dataset.theme = dark ? "dark" : "light";
  root.dataset.motion = calm ? "reduced" : "full";
  root.dataset.contrast = contrast ? "more" : "usual";
}

/** Keeps the look right until the launcher has said something about it. */
export function followSystemLook(): void {
  applyLook();
  for (const query of [
    "(prefers-color-scheme: dark)",
    "(prefers-reduced-motion: reduce)",
    "(prefers-contrast: more)",
  ]) {
    window.matchMedia(query).addEventListener("change", () => applyLook());
  }
}

export function isCalm(): boolean {
  return document.documentElement.dataset.motion === "reduced";
}

export function isDark(): boolean {
  return document.documentElement.dataset.theme === "dark";
}
