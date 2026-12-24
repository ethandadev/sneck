import { expect, test } from "@playwright/test";
import { problemsOn } from "./checks";
import { moments } from "./moments";
import { open, settle, shoot, themes } from "./open";

// States that are only there after a key or a press.
for (const [name, { window, scene, reach }] of Object.entries(moments)) {
  for (const theme of themes) {
    test(`${name} ${theme}`, async ({ browser }) => {
      const { page, complaints } = await open(browser, window, scene, { theme });
      await reach(page);
      await settle(page);
      await shoot(page, `moment-${name}-${theme}`);
      expect(await problemsOn(page)).toEqual([]);
      expect(complaints).toEqual([]);
    });
  }
  test(`${name} at 200% zoom`, async ({ browser }) => {
    const size = window === "strip" ? undefined : { width: 683, height: 384 };
    const { page } = await open(browser, window, scene, { ...(size && { size }), zoom: 2 });
    await reach(page);
    await settle(page);
    await shoot(page, `zoom-moment-${name}`);
    expect(await problemsOn(page)).toEqual([]);
  });
}
