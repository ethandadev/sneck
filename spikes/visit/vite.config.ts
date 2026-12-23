import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  root: "ui",
  plugins: [react()],
  build: { emptyOutDir: true },
  // The address in tauri.conf.json, so fail if the port is taken.
  server: { host: "localhost", port: 5174, strictPort: true },
  test: { environment: "jsdom" },
});
