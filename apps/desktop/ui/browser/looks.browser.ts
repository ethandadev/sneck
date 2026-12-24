import { type CDPSession, expect, type Page, test } from "@playwright/test";
import { scenes, type WindowName } from "../src/fake/scenes";
import { problemsOn } from "./checks";
import { moments } from "./moments";
import { open, settle, shoot, sizes, themes } from "./open";

const windows = Object.keys(scenes) as WindowName[];

// The window is 832 x 512, but a 1366 x 768 screen at 200% has only this much.
const zoomed = { width: 683, height: 384 };

test.describe("at 200% zoom", () => {
  for (const window of windows) {
    for (const scene of scenes[window]) {
      test(`${window} ${scene}`, async ({ browser }) => {
        const size = window === "strip" ? sizes.strip : zoomed;
        const { page, complaints } = await open(browser, window, scene, { size, zoom: 2 });
        await shoot(page, `zoom-${window}-${scene}`);
        expect(await problemsOn(page)).toEqual([]);
        expect(complaints).toEqual([]);
      });
    }
  }

  test("five whole rows fit", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/usual", { size: zoomed, zoom: 2 });
    const whole = await page.locator(".rows").evaluate((rows) => {
      const { top, bottom } = rows.getBoundingClientRect();
      return [...rows.querySelectorAll("[role=option]")].filter((row) => {
        const box = row.getBoundingClientRect();
        return box.top >= top - 1 && box.bottom <= Math.min(bottom, innerHeight) + 1;
      }).length;
    });
    expect(whole).toBeGreaterThanOrEqual(5);
  });
});

/** Makes every word that the interface shows 30% longer, as in German. */
async function lengthen(page: Page): Promise<void> {
  await page.evaluate(() => {
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    const texts: Text[] = [];
    while (walker.nextNode()) texts.push(walker.currentNode as Text);
    for (const text of texts) {
      const words = text.data.trim();
      if (words.length < 2 || text.parentElement?.closest("textarea, .search-marks")) continue;
      const more = "sverbindungen".repeat(8).slice(0, Math.ceil(words.length * 0.3));
      text.data = `${text.data}${more}`;
    }
  });
}

test.describe("with labels 30% longer", () => {
  for (const window of windows) {
    for (const scene of scenes[window]) {
      test(`${window} ${scene}`, async ({ browser }) => {
        const { page } = await open(browser, window, scene, { theme: "dark" });
        await lengthen(page);
        await shoot(page, `longer-${window}-${scene}`);
        // Names of targets in it are no longer what they were, so only the
        // layout counts here.
        const problems = await problemsOn(page);
        expect(problems.filter((one) => /Cut|Outside|sideways|lie on/.test(one))).toEqual([]);
      });
    }
  }
});

for (const width of [280, 320, 375, 768, 1024, 1440, 1920]) {
  const size = { width, height: 640 };
  for (const scene of ["usual", "failed"]) {
    test(`settings ${scene}, ${width} px wide`, async ({ browser }) => {
      const { page } = await open(browser, "settings", scene, { size });
      await shoot(page, `settings-${width}-${scene}`);
      expect(await problemsOn(page)).toEqual([]);
    });
  }
  for (const name of ["settings-problem", "settings-number", "settings-not-saved", "settings-theme"]) {
    test(`${name}, ${width} px wide`, async ({ browser }) => {
      const moment = moments[name];
      if (!moment) throw new Error(`There is no moment called ${name}`);
      const { page } = await open(browser, "settings", moment.scene, { size });
      await moment.reach(page);
      await settle(page);
      await shoot(page, `settings-${width}-${name.replace("settings-", "")}`);
      expect(await problemsOn(page)).toEqual([]);
    });
  }
}

test.describe("with the system set to", () => {
  const samples: [WindowName, string][] = [
    ["launcher", "search/usual"],
    ["launcher", "search/partial"],
    ["launcher", "view/list"],
    ["launcher", "view/form"],
    ["launcher", "view/alert-danger"],
    ["approval", "destroys"],
    ["approval", "sends"],
    ["settings", "usual"],
    ["strip", "usual"],
  ];
  for (const [window, scene] of samples) {
    for (const theme of themes) {
      test(`few fixed colors, ${window} ${scene} ${theme}`, async ({ browser }) => {
        const { page } = await open(browser, window, scene, { theme, forced: true });
        if (window === "launcher") await page.keyboard.press("ArrowDown");
        await shoot(page, `forced-${window}-${scene}-${theme}`);
        expect(await problemsOn(page)).toEqual([]);
      });
      test(`more contrast, ${window} ${scene} ${theme}`, async ({ browser }) => {
        const { page } = await open(browser, window, scene, { theme, contrast: true });
        await shoot(page, `contrast-${window}-${scene}-${theme}`);
        expect(await problemsOn(page)).toEqual([]);
      });
    }
    test(`reduced motion, ${window} ${scene}`, async ({ browser }) => {
      const { page } = await open(browser, window, scene, { calm: true });
      if (window === "launcher") await page.keyboard.press("ArrowDown");
      await shoot(page, `calm-${window}-${scene}`);
      expect(await problemsOn(page)).toEqual([]);
    });
    test(`Windows, ${window} ${scene}`, async ({ browser }) => {
      const { page } = await open(browser, window, scene, { system: "windows" });
      await shoot(page, `windows-${window}-${scene}`);
      expect(await problemsOn(page)).toEqual([]);
    });
  }
});

/** Holds the controls in the states that only a pointer or a key can cause. */
async function force(page: Page, session: CDPSession): Promise<void> {
  await session.send("DOM.enable");
  await session.send("CSS.enable");
  const { root } = await session.send("DOM.getDocument");
  for (const state of ["hover", "focus-visible", "active"]) {
    // A label can be hovered and pressed, and the focus is never on it.
    const parts = state === "focus-visible" ? "" : ", label";
    const { nodeIds } = await session.send("DOM.querySelectorAll", {
      nodeId: root.nodeId,
      selector: `[data-force="${state}"] :is(button, input, textarea${parts})`,
    });
    const forcedPseudoClasses = state === "focus-visible" ? ["focus", state] : [state];
    for (const nodeId of nodeIds) {
      await session.send("CSS.forcePseudoState", { nodeId, forcedPseudoClasses });
    }
  }
  await page.waitForTimeout(100);
}

for (const theme of themes) {
  test(`every control in every state, ${theme}`, async ({ browser, browserName }) => {
    test.skip(browserName !== "chromium", "Only Chromium can hold a state");
    const { page, complaints } = await open(browser, "controls", "", { theme });
    await force(page, await page.context().newCDPSession(page));
    const { height } = (await page.locator(".samples").boundingBox()) ?? { height: 900 };
    await page.setViewportSize({ width: 1440, height: Math.ceil(height) });
    await shoot(page, `controls-${theme}`);
    // The check for cut words leaves out fields, because long text scrolls in them.
    const cut = await page.locator(".date-fields input").evaluateAll((fields) =>
      fields.filter((field) => field.scrollWidth > field.clientWidth).length,
    );
    expect(cut).toBe(0);
    expect(await problemsOn(page)).toEqual([]);
    expect(complaints).toEqual([]);
  });
}
