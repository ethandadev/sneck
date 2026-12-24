import { readFileSync } from "node:fs";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

const windows = ["index", "settings", "approval", "strip", "overlay"];

/** The same rules as in the app, so that a test notices what they forbid. */
function contentSecurityPolicy(): string {
  const file = new URL("../src-tauri/tauri.conf.json", import.meta.url);
  return JSON.parse(readFileSync(file, "utf8")).app.security.csp;
}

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
  preview: {
    host: "localhost",
    port: 5174,
    strictPort: true,
    headers: { "Content-Security-Policy": contentSecurityPolicy() },
  },
  test: { environment: "jsdom" },
}));
