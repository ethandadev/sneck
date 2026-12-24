import { expect, test } from "@playwright/test";
import { problemsOn } from "./checks";
import { open } from "./open";

// A check that never finds anything looks the same as a page without problems,
// so each one has to find a mistake that is put there on purpose.
const mistakes: [name: string, html: string, found: RegExp][] = [
  ["a page wider than the window", `<div style="width: 3000px">.</div>`, /scrolls sideways/],
  [
    "cut text",
    `<div style="width: 40px; overflow: hidden; white-space: nowrap">A long line of text</div>`,
    /Cut at the side/,
  ],
  [
    "text in a fixed height",
    `<div style="width: 60px; height: 20px; overflow: hidden">Three lines of text in here</div>`,
    /Cut in height/,
  ],
  [
    "text on text",
    `<div style="position: relative"><p>Some words here</p><p style="position: absolute; inset: 0">Other words</p></div>`,
    /lie on each other/,
  ],
  [
    "text that is too pale",
    `<p style="background: rgb(255 255 255); color: rgb(190 190 190)">Pale words</p>`,
    /instead of 4.5:1 for "Pale words"/,
  ],
  [
    "the leave color on something that stays",
    `<p style="color: var(--sneck-leave)">Stays here</p>`,
    /The leave color on p/,
  ],
  ["a button without a name", `<button type="button"></button>`, /No name/],
  ["a small target", `<button type="button" style="width: 12px; height: 12px">x</button>`, /Only \d+ x 12 px/],
  ["a label that points to nothing", `<input aria-label="Name" aria-describedby="gone">`, /points to nothing: gone/],
  ["the same id twice", `<p id="twice">One</p><p id="twice">Two</p>`, /the id twice/],
  ["a changed Tab order", `<button type="button" tabindex="3">Far too early</button>`, /order of the Tab key/],
  [
    "a control that only the keyboard finds",
    `<div aria-hidden="true"><button type="button">Hidden button</button></div>`,
    /not from the keyboard/,
  ],
  [
    "a list that only a pointer scrolls",
    `<div style="height: 40px; overflow-y: auto"><p style="height: 200px">Much text</p></div>`,
    /Scrolls only with a pointer/,
  ],
  ["a heading that skips a level", `<h1>First</h1><h3>Third</h3>`, /A heading of level 3 after 1/],
  ["a picture without words", `<img src="/none.png">`, /A picture without alt/],
];

for (const [name, html, found] of mistakes) {
  test(`finds ${name}`, async ({ browser }) => {
    const { page } = await open(browser, "settings", "usual");
    expect(await problemsOn(page)).toEqual([]);
    await page.evaluate((bad) => {
      const root = document.querySelector("#root");
      if (!root) return;
      // The rules of the page forbid a style in the markup, but not one that is
      // set from a script.
      root.innerHTML = `<main>${bad.replaceAll(" style=", " data-style=")}</main>`;
      for (const one of root.querySelectorAll<HTMLElement>("[data-style]")) {
        one.style.cssText = one.dataset.style ?? "";
      }
    }, html);
    const problems = await problemsOn(page);
    expect(problems.join("\n")).toMatch(found);
  });
}
