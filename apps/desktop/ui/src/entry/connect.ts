import { isTauri } from "@tauri-apps/api/core";
import type { Link } from "../core/link";
import { TauriLink } from "../core/tauri";
import type { WindowName } from "../fake/scenes";

// Vite puts a plain true or false here, so the app has nothing of the fake.
const mayFake = import.meta.env.DEV || import.meta.env.MODE === "fake";

/** The launcher, or in a browser something that stands in for it. */
export async function connect(window: WindowName): Promise<Link> {
  if (!mayFake || isTauri()) return new TauriLink();
  const { makeFake } = await import("../fake/scenes");
  await import("../fake/drawing");
  const asked = new URLSearchParams(location.search);
  const fake = makeFake(window, {
    scene: asked.get("scene") ?? (window === "launcher" ? "search/usual" : "usual"),
    system: asked.get("system") === "windows" ? "windows" : "macos",
  });
  document.title = `${document.title} (sample data)`;
  Object.assign(globalThis, { fake });
  return fake;
}
