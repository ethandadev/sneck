import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

const windows = ["index", "settings", "approval", "strip", "overlay"];

export default defineConfig(({ mode }) => ({
  plugins: [react()],
  build: {
    // The windows with sample data are for tests and never part of the app.
    outDir: mode === "fake" ? "node_modules/.fake" : "dist",
    target: "es2022",
    rolldownOptions: {
      input: (mode === "fake" ? [...windows, "samples"] : windows).map((name) => `${name}.html`),
    },
  },
  // Tauri expects the address in tauri.conf.json, so fail if the port is taken.
  server: { host: "localhost", port: 5173, strictPort: true },
  test: { environment: "jsdom" },
}));
