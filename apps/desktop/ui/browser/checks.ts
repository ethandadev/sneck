import type { Page } from "@playwright/test";

/** Everything that is wrong with what the page shows right now, in words. An
 * empty list means that nothing was found. */
export async function problemsOn(page: Page): Promise<string[]> {
  return [
    ...(await page.evaluate(layoutProblems)),
    ...(await page.evaluate(contrastProblems)),
    ...(await page.evaluate(leaveProblems)),
    ...(await page.evaluate(accessProblems)),
  ];
}

// Each of these runs inside the page, so it cannot use anything from out here.

/** Text that is cut without a sign, sticks out of the window or lies on other
 * text. */
function layoutProblems(): string[] {
  const problems: string[] = [];
  const root = document.documentElement;
  if (root.scrollWidth > root.clientWidth) {
    problems.push(`The page scrolls sideways: ${root.scrollWidth} px in ${root.clientWidth}`);
  }
  const isUnseen = (element: Element) =>
    element.closest(".unseen, [aria-hidden='true'].search-marks") !== null;
  const nameOf = (element: Element) =>
    `${element.tagName.toLowerCase()}.${element.className} "${element.textContent?.trim().slice(0, 40)}"`;

  const texts: { element: Element; box: DOMRect }[] = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const element = node.parentElement;
    if (!element || !node.textContent?.trim() || isUnseen(element)) continue;
    if (!element.checkVisibility({ visibilityProperty: true, opacityProperty: true })) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    // How much of the text can be seen, or reached by scrolling.
    for (const box of range.getClientRects()) {
      if (box.width < 1 || box.height < 1) continue;
      let left = box.left;
      let right = box.right;
      let top = box.top;
      let bottom = box.bottom;
      let isScrolled = false;
      for (let up: Element | null = element; up; up = up.parentElement) {
        const style = getComputedStyle(up);
        const frame = up.getBoundingClientRect();
        const cutsX = style.overflowX !== "visible";
        const cutsY = style.overflowY !== "visible";
        const scrolls = (value: string) => value === "auto" || value === "scroll";
        if (cutsX && (left < frame.left - 1 || right > frame.right + 1)) {
          const isMeant = style.textOverflow === "ellipsis" || scrolls(style.overflowX);
          if (!isMeant) problems.push(`Cut at the side by ${up.className}: ${nameOf(element)}`);
          left = Math.max(left, frame.left);
          right = Math.min(right, frame.right);
        }
        if (cutsY && (top < frame.top - 1 || bottom > frame.bottom + 1)) {
          if (!scrolls(style.overflowY)) {
            // Lines may be a little higher than the letters in them.
            const lost = Math.max(frame.top - top, bottom - frame.bottom);
            if (lost > 3) problems.push(`Cut in height by ${up.className}: ${nameOf(element)}`);
          }
          isScrolled = true;
          top = Math.max(top, frame.top);
          bottom = Math.min(bottom, frame.bottom);
        }
      }
      if (right - left < 1 || bottom - top < 1) continue;
      if (!isScrolled && (left < -1 || right > innerWidth + 1)) {
        problems.push(`Outside of the window: ${nameOf(element)}`);
      }
      texts.push({ element, box: new DOMRect(left, top, right - left, bottom - top) });
    }
  }
  const allPointable = pointable();
  // What a menu or a page above it hides does not count. Something that lets it
  // show through does not hide it.
  const isSeenAt = (element: Element, x: number, y: number) => {
    for (const above of document.elementsFromPoint(x, y)) {
      if (above.contains(element) || element.contains(above)) return true;
      const ground = getComputedStyle(above).backgroundColor;
      if (ground !== "transparent" && !/[,/] ?0(\.\d+)?\)$/.test(ground)) return false;
    }
    return false;
  };
  const seen = texts.filter(({ element, box }) =>
    isSeenAt(element, box.x + box.width / 2, box.y + box.height / 2),
  );
  for (const [index, one] of seen.entries()) {
    for (const other of seen.slice(index + 1)) {
      if (one.element === other.element) continue;
      const wide = Math.min(one.box.right, other.box.right) - Math.max(one.box.x, other.box.x);
      const high = Math.min(one.box.bottom, other.box.bottom) - Math.max(one.box.y, other.box.y);
      if (wide <= 2 || high <= 4) continue;
      const x = Math.max(one.box.x, other.box.x) + wide / 2;
      const y = Math.max(one.box.y, other.box.y) + high / 2;
      if (isSeenAt(one.element, x, y) && isSeenAt(other.element, x, y)) {
        problems.push(`Two texts lie on each other: ${nameOf(one.element)}, ${nameOf(other.element)}`);
      }
    }
  }
  allPointable();
  return [...new Set(problems)];

  /** Lets a point hit everything, also what lets clicks through. */
  function pointable(): () => void {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync("* { pointer-events: auto !important; }");
    document.adoptedStyleSheets.push(sheet);
    return () => {
      document.adoptedStyleSheets = document.adoptedStyleSheets.filter((one) => one !== sheet);
    };
  }
}

/** Text with less than 4.5:1 against what really lies behind it, and signs with
 * less than 3:1. */
function contrastProblems(): string[] {
  if (matchMedia("(forced-colors: active)").matches) return [];
  type Color = [number, number, number, number];
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 1;
  const pen = canvas.getContext("2d", { willReadFrequently: true });
  const known = new Map<string, Color>();
  const read = (value: string): Color => {
    const old = known.get(value);
    if (old) return old;
    if (!pen) return [0, 0, 0, 0];
    pen.clearRect(0, 0, 1, 1);
    pen.fillStyle = "transparent";
    pen.fillStyle = value;
    pen.fillRect(0, 0, 1, 1);
    const [r = 0, g = 0, b = 0, a = 0] = pen.getImageData(0, 0, 1, 1).data;
    const color: Color = [r, g, b, a / 255];
    known.set(value, color);
    return color;
  };
  const over = (top: Color, under: Color): Color => {
    const mix = (one: number, two: number) => one * top[3] + two * (1 - top[3]);
    return [mix(top[0], under[0]), mix(top[1], under[1]), mix(top[2], under[2]), 1];
  };
  const light = ([r, g, b]: Color) => {
    const part = (value: number) => {
      const share = value / 255;
      return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
    };
    return 0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b);
  };
  const contrast = (one: Color, two: Color) => {
    const [high, low] = [light(one), light(two)].sort((a, b) => b - a) as [number, number];
    return (high + 0.05) / (low + 0.05);
  };

  const sheet = new CSSStyleSheet();
  sheet.replaceSync("* { pointer-events: auto !important; }");
  document.adoptedStyleSheets.push(sheet);
  const problems: string[] = [];
  const check = (element: Element, box: DOMRect, least: number, name: string) => {
    const x = box.x + box.width / 2;
    const y = box.y + box.height / 2;
    if (x < 0 || y < 0 || x >= innerWidth || y >= innerHeight) return;
    const stack = document.elementsFromPoint(x, y);
    // Something else covers it.
    const at = stack.findIndex((one) => one.contains(element) || element.contains(one));
    if (at !== 0) return;
    let behind: Color = [0, 0, 0, 0];
    for (const one of stack) {
      if (element !== one && element.contains(one) && !(one instanceof HTMLElement)) continue;
      const color = read(getComputedStyle(one).backgroundColor);
      if (color[3] === 0) continue;
      behind = behind[3] === 0 ? color : over(behind, color);
      if (behind[3] >= 0.999 || color[3] === 1) break;
    }
    if (behind[3] === 0) behind = read(getComputedStyle(document.body).backgroundColor);
    const style = getComputedStyle(element);
    const color = over(read(style.color), behind);
    const found = contrast(color, behind);
    if (found < least) {
      problems.push(`${found.toFixed(2)}:1 instead of ${least}:1 for ${name}`);
    }
  };
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const element = node.parentElement;
    if (!element || !node.textContent?.trim() || element.closest(".unseen, .search-marks")) continue;
    if (!element.checkVisibility({ visibilityProperty: true })) continue;
    // A picture made of a letter or a sign has its own colors.
    if (element.closest(".picture-text")) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    let box = range.getBoundingClientRect();
    // Only the part that is not cut off, such as the start of a long name.
    if (getComputedStyle(element).overflowX !== "visible") {
      const frame = element.getBoundingClientRect();
      const left = Math.max(box.left, frame.left);
      box = new DOMRect(left, box.y, Math.min(box.right, frame.right) - left, box.height);
    }
    if (box.width < 1) continue;
    check(element, box, 4.5, `"${node.textContent.trim().slice(0, 40)}"`);
  }
  for (const icon of document.querySelectorAll("svg.icon")) {
    if (!icon.checkVisibility({ visibilityProperty: true })) continue;
    check(icon, icon.getBoundingClientRect(), 3, `the icon in ${icon.parentElement?.className}`);
  }
  document.adoptedStyleSheets = document.adoptedStyleSheets.filter((one) => one !== sheet);
  return [...new Set(problems)];
}

/** The leave color on anything that does not leave the computer. */
function leaveProblems(): string[] {
  if (matchMedia("(forced-colors: active)").matches) return [];
  const probe = document.createElement("span");
  document.body.append(probe);
  const leave = new Set(
    ["", "-hover", "-pressed", "-mark"].map((name) => {
      probe.style.color = `var(--sneck-leave${name})`;
      return getComputedStyle(probe).color;
    }),
  );
  probe.remove();
  const mayLeave = ".leave-piece, .leave-arrow, .leave-mark, .leave-link, .leave-crossing";
  const problems: string[] = [];
  for (const element of document.querySelectorAll("body *")) {
    if (element.closest(mayLeave)) continue;
    const style = getComputedStyle(element);
    const colors = [
      style.color,
      style.backgroundColor,
      style.borderTopColor,
      style.borderInlineEndColor,
      style.outlineColor,
      style.fill,
      style.stroke,
    ];
    if (colors.some((color) => leave.has(color))) {
      problems.push(`The leave color on ${element.tagName.toLowerCase()}.${element.className}`);
    }
  }
  return [...new Set(problems)];
}

/** What a screen reader, a keyboard or a finger would trip over. */
function accessProblems(): string[] {
  const problems: string[] = [];
  const isShown = (element: Element) =>
    element.checkVisibility({ visibilityProperty: true }) && !element.closest("[inert]");
  const all = [...document.querySelectorAll<HTMLElement>("body *")].filter(isShown);
  const nameOf = (element: Element): string => {
    const labels = element.getAttribute("aria-labelledby")?.split(" ") ?? [];
    const words = labels.map((id) => document.getElementById(id)?.textContent ?? "").join(" ");
    const own = element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement;
    const label = own ? [...(element.labels ?? [])].map((one) => one.textContent).join(" ") : "";
    const text = element.getAttribute("role") === "listbox" || own ? "" : element.textContent;
    return (element.getAttribute("aria-label") || words || label || text || "").trim();
  };
  const describe = (element: Element) =>
    `${element.tagName.toLowerCase()}.${element.className} "${nameOf(element).slice(0, 40)}"`;

  if (!document.documentElement.lang) problems.push("The page has no language");
  if (!document.title) problems.push("The page has no title");

  const ids = new Set<string>();
  for (const element of document.querySelectorAll("[id]")) {
    if (ids.has(element.id)) problems.push(`Two elements have the id ${element.id}`);
    ids.add(element.id);
  }
  const needName =
    "button, a[href], input, textarea, select, [role='listbox'], [role='grid'], [role='dialog'], [role='alertdialog'], [role='region'], [role='group'], [role='img'], [role='combobox'], [role='option']";
  for (const element of all) {
    for (const name of [
      "aria-labelledby",
      "aria-describedby",
      "aria-controls",
      "aria-activedescendant",
    ]) {
      for (const id of element.getAttribute(name)?.split(" ") ?? []) {
        // A list that is not there yet is not an error of the field above it.
        const isWaiting = name === "aria-controls" && element.ariaExpanded === "false";
        if (!document.getElementById(id) && !isWaiting) {
          problems.push(`${name} of ${describe(element)} points to nothing: ${id}`);
        }
      }
    }
    if (element.matches(needName) && !nameOf(element)) {
      problems.push(`No name: ${element.outerHTML.slice(0, 120)}`);
    }
    if (element instanceof HTMLImageElement && element.getAttribute("alt") === null) {
      problems.push(`A picture without alt: ${element.src.slice(0, 60)}`);
    }
    if (element.matches("button, input[type='checkbox']") && !element.hasAttribute("tabindex")) {
      problems.push(`Tab skips it on a Mac: ${describe(element)}`);
    }
    if (element.tabIndex > 0) problems.push(`Breaks the order of the Tab key: ${describe(element)}`);
    const takesKeys = element.matches(
      "button, a[href], input, textarea, select, [tabindex='0']",
    );
    if (takesKeys && element.closest("[aria-hidden='true']")) {
      problems.push(`Hidden from screen readers but not from the keyboard: ${describe(element)}`);
    }
    if (element.matches("button, input, [role='option'], [role='gridcell']")) {
      const place = element.matches(".checkbox-box") ? element.closest("label") : element;
      const { width, height } = (place ?? element).getBoundingClientRect();
      // Links inside a text may be as high as their line.
      const isInText = element.matches(".leave-link");
      if (!isInText && (width < 24 || height < 24)) {
        problems.push(`Only ${Math.round(width)} x ${Math.round(height)} px: ${describe(element)}`);
      }
    }
    const scrolls = getComputedStyle(element).overflowY === "auto";
    if (scrolls && element.scrollHeight > element.clientHeight + 1) {
      const canReach =
        element.tabIndex >= 0 ||
        element.matches("[role='listbox'], [role='grid']") ||
        element.querySelector("button, a[href], input, textarea, [tabindex='0']") !== null;
      if (!canReach) problems.push(`Scrolls only with a pointer: ${describe(element)}`);
    }
    if (element.role === "listbox") {
      const isMissing = element.querySelector("[role='option']") === null;
      if (isMissing) problems.push(`A list without options: ${describe(element)}`);
    }
    if (element.role === "option" && !element.closest("[role='listbox']")) {
      problems.push(`An option without a list: ${describe(element)}`);
    }
  }
  const mains = all.filter((element) => element.matches("main"));
  if (mains.length > 1) problems.push("More than one main part");
  let level = 0;
  for (const heading of all.filter((element) => /^H[1-6]$/.test(element.tagName))) {
    const next = Number(heading.tagName[1]);
    if (next > level + 1 && !(level === 0 && next === 2)) {
      problems.push(`A heading of level ${next} after ${level}: ${heading.textContent}`);
    }
    level = next;
  }
  return [...new Set(problems)];
}
