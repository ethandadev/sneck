// Builds the interface of apps/desktop/ui with its fake launcher, on a clear
// page, and the pictures that lie behind the glass. Run from the main folder:
//   pnpm --filter @sneck/ui exec vite build --config ../../../spikes/glass/page/vite.config.mjs
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const here = (path) => fileURLToPath(new URL(path, import.meta.url));
const ui = createRequire(here("../../../apps/desktop/ui/package.json"));
const { default: react } = await import(ui.resolve("@vitejs/plugin-react"));

export default {
  root: here("."),
  base: "./",
  // The fake launcher is left out of every other build.
  mode: "fake",
  plugins: [react()],
  resolve: {
    alias: [{ find: /^@tauri-apps\/api\/core$/, replacement: here("no-tauri.ts") }],
  },
  build: {
    outDir: here("dist"),
    emptyOutDir: true,
    target: "es2022",
    rolldownOptions: { input: ["launcher.html", "stage.html", "strip.html"].map(here) },
  },
};
