import { defineConfig, devices } from "@playwright/test";

/** Looks at the real pages in a real browser, with a fake launcher behind them.
 * Chromium stands for the web view of Windows, and WebKit for the one of the
 * Mac. WebKit runs in CI on a Mac only. */
export default defineConfig({
  testDir: "browser",
  testMatch: "*.browser.ts",
  outputDir: "node_modules/.browser",
  fullyParallel: true,
  forbidOnly: true,
  // A machine that also compiles can stand still for half a minute.
  timeout: 90_000,
  workers: 2,
  reporter: [["list", { printSteps: false }]],
  use: { baseURL: "http://localhost:5174", viewport: { width: 832, height: 512 } },
  webServer: {
    command: "pnpm build:fake && pnpm preview:fake",
    url: "http://localhost:5174/samples.html",
    // One that is already there could serve the pages of another copy.
    reuseExistingServer: false,
  },
  projects: [
    {
      name: "chromium",
      use: {
        ...devices["Desktop Chrome"],
        viewport: { width: 832, height: 512 },
        // A scrollbar takes room on Windows, so the pages have to cope with it.
        launchOptions: { ignoreDefaultArgs: ["--hide-scrollbars"] },
      },
    },
    {
      name: "webkit",
      use: { ...devices["Desktop Safari"], viewport: { width: 832, height: 512 } },
    },
  ],
});
