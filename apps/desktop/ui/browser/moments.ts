import { expect, type Page } from "@playwright/test";
import type { WindowName } from "../src/fake/scenes";
import { settle } from "./open";

/** A state that a window shows only after somebody did something. */
export interface Moment {
  window: WindowName;
  scene: string;
  reach(page: Page): Promise<void>;
}

const button = (page: Page, name: RegExp) => page.getByRole("button", { name });

async function choose(page: Page, title: RegExp): Promise<void> {
  const inside = (await page.locator(".panel").count()) > 0 ? ".panel " : "";
  const row = page.locator(`${inside}[role=option][aria-selected=true]`);
  for (let count = 0; count < 20; count += 1) {
    await page.keyboard.press("ArrowDown");
    if (title.test((await row.first().textContent()) ?? "")) return;
  }
  throw new Error(`There is no row called ${title}`);
}

const launcher = (scene: string, reach: Moment["reach"]): Moment => ({
  window: "launcher",
  scene,
  reach,
});
const settings = (scene: string, reach: Moment["reach"]): Moment => ({
  window: "settings",
  scene,
  reach,
});
const approval = (scene: string, reach: (page: Page) => Promise<void>): Moment => ({
  window: "approval",
  scene,
  async reach(page) {
    await page.waitForTimeout(800);
    await page.locator(".card-facts").focus();
    await page.keyboard.press("End");
    await page.waitForTimeout(200);
    await reach(page);
  },
});
const run = (title: RegExp) => async (page: Page) => {
  await choose(page, title);
  await page.keyboard.press("Enter");
};

export const moments: { [name: string]: Moment } = {
  "row-stays": launcher("search/usual", (page) => choose(page, /Convert a time zone/)),
  "row-leaves": launcher("search/usual", (page) => choose(page, /Check the weather/)),
  "row-unknown": launcher("search/usual", (page) => choose(page, /Search tickets/)),
  "row-long": launcher("search/long", (page) => choose(page, /Quarterly report/)),
  typed: launcher("search/usual", (page) => page.keyboard.type("weather Lisbon")),
  "nothing-found": launcher("search/nothing", (page) => page.keyboard.type("zzz")),
  inside: launcher("search/long", async (page) => {
    await choose(page, /Quarterly report/);
    await page.keyboard.press("Tab");
  }),
  "confirm-trash": launcher("search/usual", async (page) => {
    await page.keyboard.type("empty the trash");
    await settle(page);
    await page.keyboard.press("Enter");
  }),
  "confirm-hidden": launcher("search/long", run(/Quarterly report/)),
  "note-undo": launcher("search/usual", run(/Start a timer/)),
  "note-changed": launcher("search/usual", run(/Timesheet/)),
  "note-network": launcher("search/usual", run(/Weather radar/)),
  "note-permission": launcher("search/usual", run(/Notes/)),
  panel: launcher("view/list", (page) => page.keyboard.press("Meta+k")),
  "panel-menu": launcher("view/list", async (page) => {
    await page.keyboard.press("Meta+k");
    await choose(page, /Set the state/);
    await page.keyboard.press("Enter");
  }),
  "panel-empty": launcher("view/list", async (page) => {
    await page.keyboard.press("Meta+k");
    await page.keyboard.type("zzz");
  }),
  "panel-long": launcher("view/long", (page) => page.keyboard.press("Meta+k")),
  dropdown: launcher("view/list", (page) => page.keyboard.press("Alt+ArrowDown")),
  "menu-in-menu": launcher("view/menus", async (page) => {
    await page.keyboard.press("Meta+k");
    await choose(page, /Move it/);
    // The house is the one to start with, so Enter leads into it at once.
    await page.keyboard.press("Enter");
    await page.keyboard.press("Enter");
  }),
  "date-day": launcher("view/dates", (page) => page.keyboard.press("Enter")),
  "date-limits": launcher("view/dates-own", async (page) => {
    await page.keyboard.press("Meta+d");
    await page.keyboard.type("2027-03-01");
    await page.keyboard.press("Enter");
  }),
  "date-month": launcher("view/dates", async (page) => {
    await page.keyboard.press("Meta+d");
    await button(page, /^Pick from a month/).click();
  }),
  "date-answer": launcher("view/dates", async (page) => {
    await page.keyboard.press("Enter");
    await page.keyboard.type("2027-01-04");
    await page.keyboard.press("Enter");
    await expect(page.getByText("The date is 2027-01-04")).toBeVisible();
  }),
  "failed-again": launcher("search/failed", async (page) => {
    await run(/Search tickets/)(page);
    await expect(button(page, /^Try again/)).toBeVisible();
  }),
  "grid-panel": launcher("view/grid", (page) => page.keyboard.press("Meta+k")),
  "form-place": launcher("view/form", (page) => page.getByLabel("Place").click()),
  "form-labels": launcher("view/form", (page) => page.getByLabel("Labels").click()),
  "form-day": launcher("view/form", (page) => button(page, /^Pick from a month/).click()),
  "form-in-field": launcher("view/form-link", async (page) => {
    await page.getByLabel("Title").fill("");
    await page.getByLabel("Place").click();
  }),
  "form-end": launcher("view/form", async (page) => {
    await page.getByLabel("Photos").fill("/Users/Shared/photo.png");
    await button(page, /^Add$/).click();
    await page.getByLabel("Photos").fill("photo.png");
    await page.getByLabel("This happened before").check();
    await page.getByLabel("Code for the door").fill("1234");
    await page.getByLabel("This happened before").scrollIntoViewIfNeeded();
  }),
  "detail-end": launcher("view/detail", async (page) => {
    await page.keyboard.press("End");
  }),
  "exact-end": launcher("view/exact", async (page) => {
    await page.keyboard.press("End");
  }),
  "pictures-end": launcher("view/text-pictures", async (page) => {
    await page.keyboard.press("End");
  }),
  "card-read": approval("usual", async () => {}),
  "card-run": approval("usual", async (page) => {
    await page.keyboard.press("Tab");
    await expect(button(page, /^Run it, then/)).toBeFocused();
  }),
  "card-send": approval("sends", async (page) => {
    await button(page, /^Run it and send/).focus();
  }),
  "card-home": approval("sends-home", async (page) => {
    await button(page, /^Run it and send/).focus();
  }),
  "card-destroy": approval("destroys", async (page) => {
    await button(page, /^Hold to empty the Trash \(214 items\) and send/).focus();
  }),
  "card-hidden-read": approval("hidden", async () => {}),
  "card-renames": approval("renames", async () => {}),
  "settings-search": settings("usual", (page) => button(page, /^Search/).click()),
  "settings-clipboard": settings("usual", (page) => button(page, /^Clipboard/).click()),
  "settings-problem": settings("file-problem", (page) => button(page, /^Clipboard/).click()),
  "settings-number": settings("usual", async (page) => {
    await button(page, /^Clipboard/).click();
    await page.getByLabel(/^Room for/).fill("a lot");
    await page.keyboard.press("Tab");
  }),
  "settings-theme": settings("usual", (page) => page.getByLabel("Theme").click()),
  "settings-not-saved": settings("not-saved", async (page) => {
    await page.getByLabel("Theme").click();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await expect(button(page, /^Try again/)).toBeVisible();
  }),
  "strip-undone": {
    window: "strip",
    scene: "usual",
    reach: async (page) => {
      await button(page, /^Undo/).click();
      await expect(page.getByText("The 12 files have their old names")).toBeVisible();
    },
  },
  "strip-not-undone": {
    window: "strip",
    scene: "failed",
    reach: async (page) => {
      await button(page, /^Undo/).click();
      await expect(button(page, /^Try again/)).toBeVisible();
    },
  },
  "strip-unsure": {
    window: "strip",
    scene: "unsure",
    reach: async (page) => {
      await button(page, /^Undo/).click();
      await expect(page.getByText(/2 files are open/)).toBeVisible();
    },
  },
};
