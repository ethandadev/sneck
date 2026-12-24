import { expect, type Page } from "@playwright/test";
import { problemsOn } from "./checks";
import { open, sent, settle, shoot, test } from "./open";

/** The name of what has the keyboard. */
const focused = (page: Page) =>
  page.evaluate(() => {
    const element = document.activeElement;
    const isField = element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement;
    const words = isField ? element.labels?.[0]?.textContent : element?.textContent;
    return (element?.getAttribute("aria-label") ?? words ?? "").trim();
  });
const selected = (page: Page) => page.locator("[role=option][aria-selected=true]");
const button = (page: Page, name: RegExp) => page.getByRole("button", { name });

test.describe("typing and choosing", () => {
  test("Enter runs the selected row once, however long it is held", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/usual");
    await page.keyboard.type("timer");
    await expect(selected(page)).toHaveAccessibleName(/^Start a timer/);
    // Playwright sends the second and third as repeats of the first.
    await page.keyboard.down("Enter");
    await page.keyboard.down("Enter");
    await page.keyboard.down("Enter");
    await page.keyboard.up("Enter");
    await settle(page);
    const started = await sent(page, "operation.start-item");
    expect(started.map(({ params }) => params)).toMatchObject([{ key: "action:start-timer" }]);
  });

  test("late results move neither the selection nor the focus", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/partial");
    await page.keyboard.type("a");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    await expect(selected(page)).toHaveCount(1);
    const before = await selected(page).getAttribute("id");
    const late = page.locator("[role=option]", { hasText: "Quarterly report" });
    await expect(late).toHaveCount(1);
    expect(await selected(page).getAttribute("id")).toBe(before);
    await expect(page.locator(".search-field")).toBeFocused();
  });

  test("a missing source is always in view and can be tried again", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/failed");
    await expect(
      page.getByText("The search in files took too long and was stopped."),
    ).toBeInViewport();
    const before = (await sent(page, "search.query")).length;
    await page.keyboard.press("F6");
    expect(await focused(page)).toBe("Try again");
    await page.keyboard.press("Enter");
    await settle(page);
    expect(await sent(page, "search.query")).toHaveLength(before + 1);
    expect(await sent(page, "operation.start-item")).toEqual([]);
  });

  test("no key does anything while an input method composes", async ({ browser }) => {
    for (const [window, scene] of [
      ["launcher", "search/usual"],
      ["launcher", "view/list"],
      ["launcher", "view/form"],
      ["launcher", "view/alert"],
      ["approval", "usual"],
    ] as const) {
      const { page } = await open(browser, window, scene);
      await page.waitForTimeout(800);
      if (scene === "search/usual") await page.keyboard.type("timer");
      await settle(page);
      const before = (await sent(page)).length;
      await page.evaluate(() => {
        const target = document.activeElement ?? document.body;
        for (const key of ["Enter", "Escape", "ArrowDown", "Tab", "1", "k", " "]) {
          for (const held of [{}, { metaKey: true }, { ctrlKey: true }]) {
            const init = { key, bubbles: true, cancelable: true, isComposing: true, ...held };
            target.dispatchEvent(new KeyboardEvent("keydown", init));
            target.dispatchEvent(new KeyboardEvent("keyup", init));
          }
        }
      });
      await settle(page);
      expect((await sent(page)).slice(before), `${window} ${scene}`).toEqual([]);
    }
  });

  test("the keys of the browser do nothing", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/usual");
    await page.evaluate(() => {
      document.body.dataset.same = "yes";
    });
    for (const key of ["F5", "Control+r", "Control+p", "Control+f", "F3", "F7", "Alt+ArrowLeft"]) {
      await page.keyboard.press(key);
    }
    await settle(page);
    await expect(page.locator("body")).toHaveAttribute("data-same", "yes");
    await expect(page.locator(".search-field")).toBeFocused();
  });

  test("Tab reaches everything in a form, from top to bottom", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/form");
    await page.locator("[data-part] button").first().focus();
    const seen: { name: string; top: number }[] = [];
    for (let count = 0; count < 40; count += 1) {
      const top = await page.evaluate(() => {
        const element = document.activeElement;
        if (!element?.closest(".form")) return -1;
        // Where it stands in the form, however far that is scrolled.
        let scrolled = 0;
        for (let up = element.parentElement; up; up = up.parentElement) scrolled += up.scrollTop;
        return element.getBoundingClientRect().top + scrolled;
      });
      const name = await focused(page);
      if (count > 0 && name === seen[0]?.name) break;
      seen.push({ name, top });
      await page.keyboard.press("Tab");
    }
    expect(seen.length).toBeGreaterThan(8);
    expect(seen.filter(({ name }) => name === "")).toEqual([]);
    const inForm = seen.map(({ top }) => top).filter((top) => top >= 0);
    expect(inForm.length).toBeGreaterThan(5);
    // Parts of one line may be a few pixels apart.
    const jumps = inForm.filter((top, at) => top < (inForm[at - 1] ?? 0) - 40);
    expect(jumps).toEqual([]);
  });
});

test.describe("holding to confirm", () => {
  const openTrash = async (page: Page) => {
    await page.keyboard.type("empty the trash");
    await expect(selected(page)).toHaveAccessibleName(/^Empty the Trash/);
    await page.keyboard.press("Enter");
    await expect(button(page, /^Hold to go on \(214 items\)/)).toBeFocused();
    await page.waitForTimeout(100);
  };

  test("a short press destroys nothing, and a complete hold does", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/usual");
    await openTrash(page);
    await page.keyboard.press("Enter");
    await page.keyboard.down("Enter");
    await page.waitForTimeout(500);
    await shoot(page, "launcher-hold-half");
    await page.keyboard.up("Enter");
    await page.waitForTimeout(1300);
    expect(await sent(page, "operation.confirm")).toEqual([]);
    await page.keyboard.down("Enter");
    await expect.poll(() => sent(page, "operation.confirm")).toHaveLength(1);
    await page.keyboard.up("Enter");
  });

  test("works the same with a pointer, and leaving the row ends it", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/usual");
    await openTrash(page);
    const box = await button(page, /^Hold to go on/).boundingBox();
    if (!box) throw new Error("no row");
    await page.mouse.move(box.x + 100, box.y + 20);
    await page.mouse.down();
    await page.waitForTimeout(500);
    await page.mouse.move(box.x + 100, box.y - 60);
    await page.waitForTimeout(1300);
    await page.mouse.up();
    expect(await sent(page, "operation.confirm")).toEqual([]);
    await page.mouse.move(box.x + 100, box.y + 20);
    await page.mouse.down();
    await expect.poll(() => sent(page, "operation.confirm")).toHaveLength(1);
    await page.mouse.up();
  });

  test("Escape goes back and nothing is destroyed", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/usual");
    await openTrash(page);
    await page.keyboard.press("Escape");
    await settle(page);
    expect(await sent(page, "operation.drop")).toHaveLength(1);
    expect(await sent(page, "operation.confirm")).toEqual([]);
    await expect(page.locator(".search-field")).toBeFocused();
  });
});

test.describe("the approval card", () => {
  test("nothing is chosen at first, so Enter alone answers nothing", async ({ browser }) => {
    const { page } = await open(browser, "approval", "usual");
    await page.waitForTimeout(800);
    await page.keyboard.press("Enter");
    await page.waitForTimeout(100);
    expect(await sent(page, "approval.answer")).toEqual([]);
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await expect.poll(() => sent(page, "approval.answer")).toHaveLength(1);
    expect((await sent(page, "approval.answer"))[0]?.params).toMatchObject({
      choice: "run-and-show",
    });
  });

  test("a card that is longer than the window has to be read first", async ({ browser }) => {
    const { page } = await open(browser, "approval", "destroys");
    await page.waitForTimeout(800);
    const run = button(page, /^Hold to empty the Trash \(214 items\), then/);
    await expect(run).toHaveAttribute("aria-disabled", "true");
    await expect(button(page, /^Skip this step/)).not.toHaveAttribute("aria-disabled");
    await page.locator(".card-facts").focus();
    await page.keyboard.press("End");
    await expect(run).not.toHaveAttribute("aria-disabled");
  });

  test("a card shows the new names and everything hidden in them", async ({ browser }) => {
    const { page } = await open(browser, "approval", "renames");
    const files = page.locator(".call-target");
    await expect(files).toHaveCount(3);
    await expect(files.nth(0)).toHaveText(
      "/Users/sample/Documents/Doors.txtNew name Doors, checked.txt1.2 KB",
    );
    await expect(files.nth(2)).toContainText("LightsU+202Etxt.exe");
    expect(await page.locator("body").innerText()).not.toContain("\u202e");
  });

  test("a usual card can be answered without scrolling", async ({ browser }) => {
    const { page } = await open(browser, "approval", "usual");
    await page.waitForTimeout(800);
    await expect(button(page, /^Run it, then show/)).not.toHaveAttribute("aria-disabled");
  });
});

test("the same card shown again starts anew and can be answered", async ({ browser }) => {
  const { page } = await open(browser, "approval", "destroys");
  await page.locator(".card-facts").focus();
  await page.keyboard.press("End");
  const run = button(page, /^Hold to empty the Trash \(214 items\), then/);
  await expect(run).not.toHaveAttribute("aria-disabled");
  await page.evaluate(() => fake.notify("approval.show", fake.last("approval.show")));
  // The end has to be on the screen again, and nothing counts at first.
  await expect(run).toHaveAttribute("aria-disabled", "true");
  await expect.poll(() => sent(page, "approval.shown")).toHaveLength(2);
  await page.waitForTimeout(800);
  await button(page, /^Skip this step/).click();
  await expect.poll(() => sent(page, "approval.answer")).toHaveLength(1);
});

test.describe("a view", () => {
  test("a path that was typed is not lost, however the field is left", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/form");
    const field = page.getByLabel("Photos");
    await field.fill("photo.png");
    await expect(page.getByText(/^Use the full path/)).toHaveCount(0);
    await page.keyboard.press("Tab");
    await page.keyboard.press("Tab");
    await expect(page.getByText(/^Use the full path/)).toBeVisible();
    await field.fill("/Users/Shared/photo.png");
    // Running the form with it still in the field says what to do.
    await page.keyboard.press("Meta+Enter");
    await expect(page.getByText("Press Add to use this path")).toBeVisible();
    await expect(field).toBeFocused();
    expect(await sent(page, "view.used")).toEqual([]);
    await page.keyboard.press("Tab");
    await page.keyboard.press("Tab");
    await expect(page.locator(".picked-path")).toHaveText("/Users/Shared/photo.png");
    await expect(field).toHaveValue("");
    await page.keyboard.press("Meta+Enter");
    await expect.poll(() => sent(page, "view.used")).toHaveLength(1);
    expect((await sent(page, "view.used"))[0]?.params).toMatchObject({
      event: { value: { values: { photos: ["/Users/Shared/photo.png"] } } },
    });
  });

  test("a press under a field that finds a mistake still counts", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/form");
    const box = page.getByLabel("This happened before");
    await page.getByLabel("Photos").fill("photo.png");
    await box.click();
    await expect(box).toBeChecked();
    await expect(page.getByText(/^Use the full path/)).toBeVisible();
    // The same for a path that is fine, and it goes along with the form.
    await page.getByLabel("Photos").fill("/Users/Shared/photo.png");
    await button(page, /^Send the report/).click();
    await expect.poll(() => sent(page, "view.used")).toHaveLength(1);
    expect((await sent(page, "view.used"))[0]?.params).toMatchObject({
      event: { value: { values: { photos: ["/Users/Shared/photo.png"], again: true } } },
    });
  });

  test("a list opens, moves and chooses with the keyboard alone", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/form");
    const place = page.getByLabel("Place");
    await place.focus();
    await page.keyboard.press("Enter");
    await expect(page.getByRole("listbox", { name: "Choices" })).toBeVisible();
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await expect(page.locator(".popup")).toBeHidden();
    await expect(place).toContainText("Hall");
    await expect(place).toBeFocused();
    await page.keyboard.press("Enter");
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("Escape");
    await expect(place).toContainText("Hall");
  });

  test("the keys on a message work, but not while a menu is open", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/toast");
    await page.keyboard.press("Meta+k");
    await page.keyboard.press("Meta+r");
    await page.keyboard.press("Escape");
    await expect(page.locator(".panel")).toBeHidden();
    expect(await sent(page, "view.used")).toEqual([]);
    await page.keyboard.press("Meta+r");
    await expect.poll(() => sent(page, "view.used")).toHaveLength(1);
    expect((await sent(page, "view.used"))[0]?.params).toMatchObject({
      event: { handler: "again" },
    });
  });

  test("a menu that its keys open gets filled, and what comes late does not run", async ({
    browser,
  }) => {
    const { page } = await open(browser, "launcher", "view/menu");
    const ran = async () =>
      (await sent(page, "view.used"))
        .map(({ params }) => (params as { event: { handler: string } }).event.handler)
        .filter((handler) => handler !== "people");
    /** Presses Enter in the moment in which the first row changes. */
    const enterOnChange = () =>
      page.evaluate(() => {
        const first = () => document.querySelector(".panel [role=option]")?.textContent;
        const before = first();
        const watch = new MutationObserver(() => {
          if (first() === before || first() === undefined) return;
          watch.disconnect();
          const enter = { key: "Enter", code: "Enter", bubbles: true, cancelable: true };
          setTimeout(() => document.activeElement?.dispatchEvent(new KeyboardEvent("keydown", enter)));
        });
        watch.observe(document.body, { subtree: true, childList: true, characterData: true });
      });
    await enterOnChange();
    await page.keyboard.press("Meta+Shift+g");
    await expect(page.locator(".panel")).toContainText("Loading the actions");
    await expect(selected(page).filter({ hasText: "Ana" })).toBeVisible();
    await page.waitForTimeout(100);
    expect(await ran()).toEqual([]);
    await enterOnChange();
    await page.keyboard.type("c");
    await expect(selected(page).filter({ hasText: "Cleo" })).toBeVisible();
    await page.waitForTimeout(400);
    expect(await ran()).toEqual([]);
    await page.keyboard.press("Enter");
    await expect.poll(ran).toEqual(["give-Cleo"]);
  });

  test("the open actions stay with their item, whatever the pointer passes", async ({
    browser,
  }) => {
    const { page } = await open(browser, "launcher", "view/list");
    const before = await selected(page).first().getAttribute("id");
    await button(page, /^More actions/).click();
    await expect(page.locator(".panel")).toBeVisible();
    await page.mouse.move(120, 300);
    await page.mouse.move(120, 200);
    await expect(page.locator(".panel")).toBeVisible();
    await page.mouse.down();
    await page.mouse.up();
    await expect(page.locator(".panel")).toBeHidden();
    expect(await selected(page).getAttribute("id")).toBe(before);
    await expect(page.locator(".search-field")).toBeFocused();
    expect(await sent(page, "view.used")).toEqual([]);
  });

  test("the open actions close when their item is gone", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/list");
    await page.keyboard.press("Meta+k");
    await expect(page.locator(".panel")).toBeVisible();
    await page.evaluate(() => {
      const { update } = fake.last("view.changed");
      const nodes = update.changes.flatMap((one) => (one.change === "put" ? [one.node] : []));
      const today = nodes.find((node) => node.kind === "section" && node.title === "Today");
      if (!today) throw new Error("no section");
      const children = today.children.slice(1);
      const changes = [{ change: "children" as const, id: today.id, children }];
      fake.notify("view.changed", { update: { ...update, revision: 2, changes }, effects: {} });
      // Too soon to be meant for the item that is there now.
      const init = { key: "Enter", bubbles: true, cancelable: true };
      document.activeElement?.dispatchEvent(new KeyboardEvent("keydown", init));
    });
    await expect(page.locator(".panel")).toBeHidden();
    await expect(selected(page)).toHaveAccessibleName(/^Sample ticket 2/);
    await expect(page.locator(".search-field")).toBeFocused();
    await settle(page);
    expect(await sent(page, "view.used")).toEqual([]);
  });
});

test("the keyboard comes back to where it was after a panel, a menu and a question", async ({
  browser,
}) => {
  for (const [scene, opens] of [
    ["view/list", "Meta+k"],
    ["view/list", "Alt+ArrowDown"],
    ["view/list", "Control+x"],
    ["view/grid", "Meta+k"],
    ["view/detail", "Meta+k"],
    ["view/form", "Meta+k"],
    ["view/alert", undefined],
  ] as const) {
    const { page } = await open(browser, "launcher", scene);
    const before = opens ? await page.evaluate(() => document.activeElement?.className) : "search-field";
    if (opens) await page.keyboard.press(opens);
    await expect(page.locator(".panel, .popup, [role=alertdialog]")).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.locator(".panel, .popup, [role=alertdialog]")).toBeHidden();
    const after = await page.evaluate(() => document.activeElement?.className);
    expect(after, `${scene} ${opens}`).toBe(before);
  }
});

test("a long list of what gets destroyed scrolls with the keyboard", async ({ browser }) => {
  const { page } = await open(browser, "launcher", "search/usual");
  await page.keyboard.type("empty the trash");
  await settle(page);
  await page.keyboard.press("Enter");
  await expect(button(page, /^Hold to go on \(214 items\)/)).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  const text = page.locator(".question-text");
  await expect(text).toBeFocused();
  await page.keyboard.press("End");
  await expect(page.getByText("Old report 214.txt")).toBeInViewport();
  expect(await sent(page, "operation.confirm")).toEqual([]);
});

test.describe("undo", () => {
  test("the offer stays for 8 seconds, and longer under a pointer", async ({ browser }) => {
    const { page } = await open(browser, "strip", "usual", { size: { width: 360, height: 300 } });
    const undo = button(page, /^Undo$/);
    await expect(undo).toBeVisible();
    await page.mouse.move(100, 20);
    await page.waitForTimeout(9000);
    await expect(undo).toBeVisible();
    await page.mouse.move(100, 280);
    await page.waitForTimeout(5000);
    await expect(undo).toBeVisible();
    await expect(undo).toBeHidden({ timeout: 6000 });
  });

  test("the offer stays while the keyboard is in it, also when the pointer leaves", async ({
    browser,
  }) => {
    const { page } = await open(browser, "strip", "usual", { size: { width: 360, height: 300 } });
    const undo = button(page, /^Undo$/);
    await undo.focus();
    await page.mouse.move(100, 20);
    await page.mouse.move(100, 280);
    await page.waitForTimeout(9000);
    await expect(undo).toBeVisible();
    await undo.blur();
    await expect(undo).toBeHidden({ timeout: 9000 });
  });

  test("takes it back and says so", async ({ browser }) => {
    const { page } = await open(browser, "strip", "usual");
    await button(page, /^Undo$/).click();
    await expect(page.getByText("The 12 files have their old names")).toBeVisible();
  });

  test("a failure says what is left, and offers another try only where that is safe", async ({
    browser,
  }) => {
    const { page: safe } = await open(browser, "strip", "failed");
    await button(safe, /^Undo$/).click();
    await expect(safe.getByText("keep their names. Nothing was changed.")).toBeVisible();
    await expect(button(safe, /^Try again$/)).toBeVisible();
    const { page: unsure } = await open(browser, "strip", "unsure");
    await button(unsure, /^Undo$/).click();
    await expect(unsure.getByText("It may have happened all the same.")).toBeVisible();
    await expect(unsure.getByRole("button")).toHaveCount(0);
  });
});

test("only one bar is solid, and it is the one that Enter runs", async ({ browser }) => {
  const solid = (page: Page) => page.locator(".bar-ink:visible");
  const over = [
    ["view/list", "Meta+k", ".panel"],
    ["view/list", "Alt+ArrowDown", ".popup"],
    ["view/detail", "Meta+k", ".panel"],
    ["view/grid", "Meta+k", ".panel"],
  ] as const;
  for (const [scene, keys, menu] of over) {
    const { page } = await open(browser, "launcher", scene);
    await expect(solid(page), scene).toHaveCount(1);
    await page.keyboard.press(keys);
    await expect(page.locator(menu)).toBeVisible();
    await expect(solid(page), `${scene} with a menu`).toHaveCount(1);
    await expect(page.locator(`${menu} .bar-ink`)).toHaveCount(1);
    await page.keyboard.press("Escape");
    await expect(solid(page), `${scene} without it again`).toHaveCount(1);
  }
  const { page } = await open(browser, "launcher", "view/dates");
  await page.keyboard.press("Enter");
  await expect(page.locator(".panel-date")).toBeVisible();
  await expect(solid(page)).toHaveCount(0);
});

test.describe("the bar for scrolling", () => {
  const parts = (page: Page) =>
    page.evaluate(() => {
      const box = (selector: string) =>
        document.querySelector(selector)?.getBoundingClientRect() ?? new DOMRect();
      const thumb = box(".scroll-thumb");
      return { thumb, line: box(".line").right - 4, top: document.querySelector(".rows")?.scrollTop };
    });

  test("stands left of the line and follows the list", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/many");
    const start = await parts(page);
    expect(start.thumb.right).toBeLessThanOrEqual(start.line);
    expect(start.thumb.height).toBeGreaterThanOrEqual(24);
    await page.keyboard.press("Meta+ArrowDown");
    await settle(page);
    const end = await parts(page);
    const rows = (await page.locator(".rows").boundingBox()) ?? { y: 0, height: 0 };
    expect(end.thumb.top).toBeGreaterThan(start.thumb.top);
    expect(end.thumb.bottom).toBeLessThanOrEqual(rows.y + rows.height);
    expect(end.thumb.bottom).toBeGreaterThan(rows.y + rows.height - 12);
  });

  test("can be dragged, and the keyboard stays in the field", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/many");
    const { thumb } = await parts(page);
    const x = thumb.left + thumb.width / 2;
    await page.mouse.move(x, thumb.top + 5);
    await page.mouse.down();
    await page.mouse.move(x, thumb.top + 105, { steps: 5 });
    await page.mouse.up();
    const after = await parts(page);
    expect(Math.abs(after.thumb.top - thumb.top - 100)).toBeLessThan(2);
    expect(after.top).toBeGreaterThan(100_000);
    // Moving on after letting go does nothing.
    await page.mouse.move(x, thumb.top + 205);
    expect((await parts(page)).top).toBe(after.top);
    await expect(page.locator(".search-field")).toBeFocused();
    expect(await sent(page, "operation.start-item")).toEqual([]);
  });

  test("is not there while everything fits", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/usual");
    await page.keyboard.type("timer");
    await settle(page);
    await expect(page.locator(".scroll-bar")).toBeHidden();
  });
});

test.describe("what the contracts added", () => {
  const values = async (page: Page) =>
    (await sent(page, "view.used")).map(({ params }) => (params as { event: object }).event);

  test("an action asks for its date first and gets it as its value", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/dates");
    await page.keyboard.press("Enter");
    await expect(page.getByLabel("Date", { exact: true })).toBeFocused();
    expect(await values(page)).toEqual([]);
    await page.keyboard.type("2027-13-40");
    await page.keyboard.press("Enter");
    await expect(page.locator(".panel-date .field-error")).toBeVisible();
    expect(await values(page)).toEqual([]);
    await page.getByLabel("Date", { exact: true }).fill("2027-01-04");
    await page.keyboard.press("Enter");
    await expect(page.locator(".panel-date")).toHaveCount(0);
    await expect
      .poll(() => values(page))
      .toMatchObject([{ handler: "day", value: { kind: "value", value: "2027-01-04" } }]);
  });

  test("its limits count, and Escape goes back without a date", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/dates");
    await page.keyboard.press("Meta+d");
    await page.keyboard.type("2027-03-01");
    await page.keyboard.press("Enter");
    await expect(page.locator(".panel-date .field-error")).toBeVisible();
    // Tab stays inside, because the page below has no keys now.
    for (let count = 0; count < 8; count += 1) {
      await page.keyboard.press("Tab");
      const isInside = await page.evaluate(
        () => document.activeElement?.closest(".panel-date, .popup") !== null,
      );
      expect(isInside).toBe(true);
    }
    await page.keyboard.press("Escape");
    await expect(page.locator(".panel-date")).toHaveCount(0);
    expect(await values(page)).toEqual([]);
  });

  test("menus start where they say, and Back leads up one by one", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/menus");
    const row = page.locator(".panel [aria-selected=true]");
    // Straight into the innermost one, by its own keys.
    await page.keyboard.press("Meta+Shift+f");
    await expect(row).toContainText("Kitchen");
    for (const [title, name] of [
      ["First floor", "Into the house"],
      ["Into the house", "Move it"],
    ] as const) {
      await page.keyboard.press("Escape");
      await expect(row).toContainText(title);
      await expect(page.getByRole("dialog", { name })).toBeVisible();
    }
    await page.keyboard.press("Escape");
    await expect(row).toContainText("Move it");
    await page.keyboard.press("Escape");
    await expect(page.locator(".panel")).toHaveCount(0);
    // The house was told that it opened, once and only when it was on the screen.
    expect(await values(page)).toMatchObject([{ handler: "house" }]);
  });

  test("a form tells which field has the keyboard and can start over", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/form-link");
    await expect(page.getByText("You are in the field Title")).toBeVisible();
    const title = page.getByLabel("Title");
    await title.fill("Something else");
    await page.getByLabel("What happens").fill("It scrapes");
    await page.getByLabel("Place").focus();
    await expect(page.getByText("You are in the field Place")).toBeVisible();
    await page.keyboard.press("Meta+Shift+x");
    await expect(title).toHaveValue("Door does not close");
    await expect(page.getByLabel("What happens")).toHaveValue("");
  });

  test("the link of a form opens through the launcher", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/form-link");
    await button(page, /^How to report/).click();
    await expect
      .poll(() => sent(page, "view.open-link"))
      .toMatchObject([{ params: { url: "https://guide.example/report" } }]);
  });

  test("an address shows what is hidden in it", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/form-link-hidden");
    const link = button(page, /^Open the list/);
    await expect(link).toHaveText("Open the list sample-notes://lists/aU+202Egnp.app, opens another app");
    await link.click();
    await expect
      .poll(() => sent(page, "view.open-link"))
      .toMatchObject([{ params: { url: "sample-notes://lists/a\u202egnp.app" } }]);
  });

  test("a message that is closed says so with its number", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/dates");
    await page.keyboard.press("Enter");
    await page.keyboard.type("2027-01-04");
    await page.keyboard.press("Enter");
    await expect(page.getByText("The date is 2027-01-04")).toBeVisible();
    await button(page, /^Close/).click();
    await expect(page.getByText("The date is 2027-01-04")).toHaveCount(0);
    await expect.poll(() => sent(page, "view.toast-closed")).toHaveLength(1);
  });

  test("the buttons of a closing message work once", async ({ browser }) => {
    const { page } = await open(browser, "strip", "offers");
    await button(page, /^Copy its path/).click();
    await expect.poll(() => sent(page, "strip.gone")).toHaveLength(1);
    expect((await sent(page, "strip.gone"))[0]?.params).toMatchObject({ pressed: "strip-1" });
    await page.waitForTimeout(500);
    expect(await sent(page, "strip.gone")).toHaveLength(1);
  });

  test("hints are read aloud and shown to a pointer", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/hints");
    const row = page.locator("[role=option]").first();
    await expect(row).toHaveAccessibleDescription(/Reported on Monday.*It scrapes at the top/);
    await expect(row.locator(".row-title")).toHaveAttribute("title", /The whole title/);
  });

  test("a text draws the pictures of its message and opens none of them", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "view/text-pictures");
    const text = page.locator(".markdown");
    await expect(text.getByRole("img", { name: "A door that is 240 points wide" })).toBeVisible();
    const wide = await text.getByRole("img", { name: /240 points/ }).boundingBox();
    expect(wide?.width).toBe(240);
    await expect(text.getByText("a door that never came")).toBeVisible();
    await expect(text.getByRole("button")).toHaveCount(0);
    expect(await page.evaluate(() => document.documentElement.outerHTML)).not.toContain(
      "sneck-picture:",
    );
  });

  test("a view that failed starts again from the row that opened it", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/failed");
    await page.keyboard.type("tickets");
    await expect(selected(page)).toHaveAccessibleName(/^Search tickets/);
    await page.keyboard.press("Enter");
    await button(page, /^Try again/).click();
    await expect(page.locator("[role=option]").first()).toBeVisible();
    expect(await sent(page, "operation.start-item")).toHaveLength(2);
  });
});

test("a theme is chosen with the keyboard and only a change is saved", async ({ browser }) => {
  const { page } = await open(browser, "settings", "usual");
  await page.keyboard.press("Tab");
  while (!(await page.getByLabel("Theme").evaluate((one) => one === document.activeElement))) {
    await page.keyboard.press("Tab");
  }
  for (const last of ["Escape", "Enter"]) {
    await page.keyboard.press("Enter");
    await page.keyboard.press(last);
    await expect(page.locator(".popup")).toBeHidden();
  }
  expect(await sent(page, "settings.change")).toEqual([]);
  await page.keyboard.press("Enter");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect.poll(() => sent(page, "settings.change")).toHaveLength(1);
  expect((await sent(page, "settings.change"))[0]?.params).toMatchObject({ value: "dark" });
  await expect(page.getByLabel("Theme")).toContainText("Dark");
  await expect(page.getByLabel("Theme")).toBeFocused();
});

test("a damaged setting is only replaced when the person does it", async ({ browser }) => {
  const { page } = await open(browser, "settings", "file-problem");
  await expect(page.getByText(/^The saved value cannot be read. Pick a theme/)).toBeVisible();
  await page.getByLabel("Theme").click();
  await page.getByRole("option", { name: "Same as the system" }).click();
  await expect.poll(() => sent(page, "settings.change")).toHaveLength(1);
  await expect(page.getByText(/^The saved value/)).toHaveCount(0);
  await button(page, /^Clipboard/).click();
  await expect(page.getByLabel("Remember what I copy")).not.toBeChecked();
  await expect(page.getByText(/Tick the box to keep what you copy/)).toBeVisible();
  // Going through the field with the number saves nothing.
  await page.getByLabel(/^Room for/).focus();
  await page.keyboard.press("Tab");
  await settle(page);
  expect(await sent(page, "settings.change")).toHaveLength(1);
  await page.getByLabel("Remember what I copy").check();
  await expect.poll(() => sent(page, "settings.change")).toHaveLength(2);
  await expect(page.getByText(/something is wrong here/)).toHaveCount(0);
});

test.describe("motion", () => {
  /** What moves right now, apart from the sign of something that goes on. */
  const moving = (page: Page) =>
    page.evaluate(() =>
      document
        .getAnimations()
        .filter((one) => (one as CSSAnimation).animationName !== "icon-spin")
        .map((one) => {
          const effect = one.effect as KeyframeEffect;
          return {
            what: (one as CSSTransition).transitionProperty ?? "an animation",
            length: Number(effect.getTiming().duration),
          };
        }),
    );

  test("opening, typing and late results never animate", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/partial");
    const seen = await moving(page);
    for (const letter of "weather") {
      await page.keyboard.type(letter);
      seen.push(...(await moving(page)));
    }
    for (let count = 0; count < 8; count += 1) {
      await page.waitForTimeout(100);
      seen.push(...(await moving(page)));
    }
    expect(seen).toEqual([]);
  });

  test("an arrow eases the bar, and not with reduced motion", async ({ browser }) => {
    for (const calm of [false, true]) {
      const { page } = await open(browser, "launcher", "search/usual", { calm });
      const seen: { what: string; length: number }[] = [];
      for (let count = 0; count < 5; count += 1) {
        await page.keyboard.press("ArrowDown");
        seen.push(...(await moving(page)));
        await page.waitForTimeout(200);
      }
      if (calm) expect(seen).toEqual([]);
      else {
        expect(seen.length).toBeGreaterThan(0);
        expect(seen.filter(({ what, length }) => what !== "transform" || length > 200)).toEqual([]);
      }
    }
  });

  test("the marked words cross the line only when they really leave", async ({ browser }) => {
    const { page } = await open(browser, "launcher", "search/usual");
    await page.evaluate(() => {
      const animate = Element.prototype.animate;
      Element.prototype.animate = function (...parts) {
        const animation = animate.apply(this, parts);
        // Stands still on the way, so that it can be looked at.
        animation.pause();
        animation.currentTime = 150;
        return animation;
      };
      new MutationObserver((changes) => {
        for (const { addedNodes } of changes) {
          for (const node of addedNodes) {
            if ((node as Element).className !== "leave-crossing") continue;
            document.body.dataset.crossed = node.textContent ?? "";
          }
        }
      }).observe(document.body, { childList: true });
    });
    await page.keyboard.type("weather Lisbon");
    await settle(page);
    await expect(page.locator("body")).not.toHaveAttribute("data-crossed");
    await page.keyboard.press("Enter");
    await expect(page.locator("body")).toHaveAttribute("data-crossed", "Lisbon");
    // It is gone afterwards, and nothing of it stays.
    await expect(page.locator(".leave-crossing")).toHaveCount(0);
  });
});

/** How long the page needs for keys, from the event to its new layout. */
async function timeKeys(page: Page) {
  return page.evaluate(async () => {
    const field = document.querySelector<HTMLInputElement>(".search-field");
    const at = () =>
      document.querySelector("[aria-selected=true]")?.getAttribute("aria-posinset") ?? "0";
    const press = async (key: string, more: KeyboardEventInit = {}) => {
      // A frame in between, as between two real keys.
      await new Promise<void>((done) => requestAnimationFrame(() => setTimeout(done, 0)));
      const before = at();
      const since = performance.now();
      const init = { key, code: key, bubbles: true, cancelable: true, ...more };
      field?.dispatchEvent(new KeyboardEvent("keydown", init));
      // React draws right after the event and not during it.
      for (let turn = 0; at() === before; turn += 1) {
        if (turn > 1000) throw new Error(`Nothing happened after row ${before}`);
        await Promise.resolve();
      }
      document.querySelector(".rows")?.getBoundingClientRect();
      return performance.now() - since;
    };
    const steps: number[] = [];
    const jumps: number[] = [];
    for (let round = 0; round < 20; round += 1) {
      for (let count = 0; count < 5; count += 1) steps.push(await press("ArrowDown"));
      jumps.push(await press("ArrowDown", { metaKey: true }));
      for (let count = 0; count < 5; count += 1) steps.push(await press("ArrowUp"));
      jumps.push(await press("ArrowUp", { metaKey: true }));
    }
    const middle = (times: number[]) => times.sort((a, b) => a - b)[times.length >> 1] ?? 0;
    return {
      step: middle(steps),
      jump: middle(jumps),
      drawn: document.querySelectorAll(".row").length,
      count: Number(document.querySelector(".row[role=option]")?.getAttribute("aria-setsize")),
    };
  });
}

test("a list of 100,000 rows is as fast as a short one", async ({ browser }) => {
  const short = await timeKeys((await open(browser, "launcher", "search/usual")).page);
  const { page } = await open(browser, "launcher", "search/many");
  const long = await timeKeys(page);
  console.log("Milliseconds for a key:", JSON.stringify({ short, long }));
  expect(long.count).toBe(100_000);
  expect(long.drawn).toBeLessThan(60);
  // Compared with each other, because the tests share the computer with others.
  expect(long.step).toBeLessThan(short.step * 2 + 4);
  expect(long.jump).toBeLessThan(short.jump * 2 + 8);
  expect(await problemsOn(page)).toEqual([]);
});

test("the contrast themes of Windows keep the icon on the bar and a hold visible", async ({
  browser,
}) => {
  const has = async (page: Page, selector: string, property: string, color: string) => {
    const [found, wanted] = await page.locator(selector).evaluate(
      (element, [name = "", system = ""]) => {
        const probe = document.body.appendChild(document.createElement("i"));
        probe.style.color = system;
        const colors = [getComputedStyle(element).getPropertyValue(name), getComputedStyle(probe).color];
        probe.remove();
        return colors;
      },
      [property, color],
    );
    expect(found, `${selector} has ${color}`).toBe(wanted);
  };
  for (const theme of ["light", "dark"] as const) {
    const { page } = await open(browser, "launcher", "view/list", { theme, forced: true });
    // The second row has an icon with a color of its own.
    await page.keyboard.press("ArrowDown");
    const row = "[role=option][aria-selected=true]";
    await has(page, ".bar-ink", "background-color", "Highlight");
    await has(page, `${row} .row-picture .icon`, "color", "HighlightText");
    await page.keyboard.press("Meta+k");
    await expect(page.locator(".panel")).toBeVisible();
    await has(page, `.panel ${row} .menu-check .icon`, "color", "HighlightText");
    await shoot(page, `forced-menu-${theme}`);

    const alert = await open(browser, "launcher", "view/alert-danger", { theme, forced: true });
    await alert.page.keyboard.press("ArrowUp");
    await expect(button(alert.page, /^Hold to delete/)).toBeFocused();
    await alert.page.keyboard.down("Enter");
    await alert.page.waitForTimeout(500);
    await shoot(alert.page, `forced-hold-${theme}`);
    await has(alert.page, ".choice .bar-ink", "background-color", "Canvas");
    await has(alert.page, ".choice-fill", "background-color", "Highlight");
    await alert.page.keyboard.up("Enter");
  }
});

test("the ring around the facts of a card stays on this side of the line", async ({ browser }) => {
  const { page } = await open(browser, "approval", "renames");
  await page.locator(".card-facts").focus();
  await page.keyboard.press("PageDown");
  const ring = await page.locator(".scroll").evaluate((element) => {
    const { borderTopStyle, borderTopWidth, width } = getComputedStyle(element, "::after");
    return { style: borderTopStyle, border: borderTopWidth, width: Number.parseFloat(width) };
  });
  const head = await page.locator(".card-head").boundingBox();
  expect(ring).toEqual({ style: "solid", border: "2px", width: head?.width });
});

test("every control shows a focus ring of 2 px", async ({ browser }) => {
  const { page } = await open(browser, "controls", "");
  const count = await page.locator(".samples :is(button, input, textarea)").count();
  const weak: string[] = [];
  for (let at = 0; at < count; at += 1) {
    await page.keyboard.press("Tab");
    const found = await page.evaluate(() => {
      const element = document.activeElement ?? document.body;
      const { outlineStyle, outlineWidth } = getComputedStyle(element);
      const isRing = outlineStyle === "solid" && Number.parseFloat(outlineWidth) >= 2;
      return isRing ? undefined : `${element.tagName} ${element.className}`;
    });
    if (found) weak.push(found);
  }
  expect(weak).toEqual([]);
});
