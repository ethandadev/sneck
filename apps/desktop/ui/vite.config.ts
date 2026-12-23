import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  // Tauri expects the address in tauri.conf.json, so fail if the port is taken.
  server: { host: "localhost", port: 5173, strictPort: true },
  test: { environment: "jsdom" },
});
