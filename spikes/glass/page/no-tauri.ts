// Stands in for "@tauri-apps/api/core" in this page alone. The page runs inside
// Tauri here, but it has to take the fake launcher as it does in a browser.
export * from "../../../apps/desktop/ui/node_modules/@tauri-apps/api/core.js";

export function isTauri(): boolean {
  return false;
}
