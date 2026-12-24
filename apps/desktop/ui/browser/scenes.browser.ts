import { expect } from "@playwright/test";
import { scenes, type WindowName } from "../src/fake/scenes";
import { problemsOn } from "./checks";
import { open, shoot, test, themes } from "./open";

// Every state of every window, as it is drawn on its own.
for (const window of Object.keys(scenes) as WindowName[]) {
  for (const scene of scenes[window]) {
    for (const theme of themes) {
      test(`${window} ${scene} ${theme}`, async ({ browser }) => {
        const { page, complaints } = await open(browser, window, scene, { theme });
        // The first of its steps is still beyond the edge of the screen.
        if (window === "overlay" && scene === "steps") {
          await expect(page.locator(".overlay svg")).toBeInViewport({ ratio: 1 });
        }
        await shoot(page, `${window}-${scene}-${theme}`);
        expect(await problemsOn(page)).toEqual([]);
        expect(complaints).toEqual([]);
      });
    }
  }
}
