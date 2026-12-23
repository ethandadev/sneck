import type { Look, System } from "@sneck/contracts";
import { createContext, use } from "react";

export interface Surroundings {
  system: System;
  /** Decides how the system calls a permission. */
  version: readonly [number, number];
}

/** What the window assumes until the launcher says it. */
export function guessSurroundings(): Surroundings {
  const system = /Mac/.test(navigator.userAgent) ? "macos" : "windows";
  return { system, version: system === "macos" ? [26, 5] : [10, 0] };
}

export const SurroundingsContext = createContext<Surroundings>({
  system: "macos",
  version: [26, 5],
});

export function useSurroundings(): Surroundings {
  return use(SurroundingsContext);
}

/** Passes the look on to the styles. Without one the system decides, which is
 * what a window shows before the launcher has said anything. */
export function applyLook(look?: Look): void {
  const root = document.documentElement;
  const prefers = (query: string) => window.matchMedia(query).matches;
  const theme = look?.theme ?? (prefers("(prefers-color-scheme: dark)") ? "dark" : "light");
  const calm = look?.reduced_motion ?? prefers("(prefers-reduced-motion: reduce)");
  const contrast = look?.more_contrast ?? prefers("(prefers-contrast: more)");
  root.dataset.theme = theme;
  root.dataset.motion = calm ? "reduced" : "full";
  root.dataset.contrast = contrast ? "more" : "usual";
}

export function isCalm(): boolean {
  return document.documentElement.dataset.motion === "reduced";
}

export function isDark(): boolean {
  return document.documentElement.dataset.theme === "dark";
}
