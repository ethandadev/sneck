import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { type Browser, expect, type Page, test as base } from "@playwright/test";
import type { WindowName } from "../src/fake/scenes";
import type { FakeCore } from "../src/fake/core";

declare global {
  /** What stands in for the launcher, put there by `src/entry/connect.ts`. */
  var fake: FakeCore;
}

export type Theme = "light" | "dark";
export const themes: Theme[] = ["light", "dark"];

const files: Record<WindowName, string> = {
  launcher: "index.html",
  settings: "settings.html",
  approval: "approval.html",
  strip: "strip.html",
  overlay: "overlay.html",
};

export const sizes: Record<WindowName, { width: number; height: number }> = {
  launcher: { width: 832, height: 512 },
  settings: { width: 1024, height: 640 },
  approval: { width: 832, height: 512 },
  strip: { width: 360, height: 48 },
  overlay: { width: 1024, height: 640 },
};

// Next to the other things that nobody commits. SNECK_SHOTS puts them elsewhere.
const folder =
  process.env.SNECK_SHOTS ?? fileURLToPath(new URL("../node_modules/.shots", import.meta.url));
mkdirSync(folder, { recursive: true });

export interface Wish {
  theme?: Theme;
  size?: { width: number; height: number };
  /** 2 shows everything twice as large in the same number of pixels. */
  zoom?: number;
  calm?: boolean;
  contrast?: boolean;
  forced?: boolean;
  system?: "macos" | "windows";
}

/** Closes the pages of each test after it. A few hundred open ones take all the
 * memory of the machine. */
export const test = base.extend<{ closesPages: void }>({
  closesPages: [
    async ({ browser }, use) => {
      await use();
      await Promise.all(browser.contexts().map((context) => context.close()));
    },
    { auto: true },
  ],
});

/** A page with one state of one window, and a list of everything that the
 * browser complained about. */
export async function open(
  browser: Browser,
  window: WindowName | "controls",
  scene: string,
  wish: Wish = {},
): Promise<{ page: Page; complaints: string[] }> {
  const size =
    wish.size ?? (window === "controls" ? { width: 1440, height: 900 } : sizes[window]);
  const context = await browser.newContext({
    baseURL: "http://localhost:5174",
    viewport: size,
    deviceScaleFactor: wish.zoom ?? 1,
    colorScheme: wish.theme ?? "light",
    reducedMotion: wish.calm ? "reduce" : "no-preference",
    contrast: wish.contrast ? "more" : "no-preference",
    forcedColors: wish.forced ? "active" : "none",
  });
  const page = await context.newPage();
  const complaints: string[] = [];
  page.on("pageerror", (error) => complaints.push(error.message));
  page.on("console", (message) => {
    if (["error", "warning"].includes(message.type())) complaints.push(message.text());
  });
  const address =
    window === "controls"
      ? "samples.html?show=controls"
      : `${files[window]}?scene=${scene}&system=${wish.system ?? "macos"}`;
  await page.goto(address);
  await settle(page);
  return { page, complaints };
}

/** Waits until nothing on the page is about to change. */
export async function settle(page: Page): Promise<void> {
  await expect(page.locator("#root > *")).not.toHaveCount(0);
  await page.evaluate(() => document.fonts.ready);
  await page.waitForLoadState("networkidle");
  // Long enough for the gray shapes and for the last answer of the fake.
  await page.waitForTimeout(250);
}

export async function shoot(page: Page, name: string): Promise<void> {
  await page.screenshot({
    path: `${folder}/${name.replaceAll("/", "-")}.png`,
    animations: "disabled",
  });
}

/** Everything that the window has sent so far. */
export function sent(page: Page, method?: string): Promise<{ method: string; params: unknown }[]> {
  return page.evaluate(
    (wanted) => fake.log.filter((one) => wanted === undefined || one.method === wanted),
    method,
  );
}
