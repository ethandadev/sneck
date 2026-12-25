// Runs in every page that the camera opens, before the page itself. It gives each
// element with data-symbol the symbol of the system with that name.
(() => {
  const main = globalThis;
  const problems = [];
  const missing = new Set();
  const known = new Map();
  let open = 0;
  let last = performance.now();

  const complain = (kind, words) => problems.push(`${kind}: ${words}`.slice(0, 500));
  addEventListener("error", (event) =>
    complain("error", event.message ?? `${event.target?.tagName} did not load`), true);
  addEventListener("unhandledrejection", (event) => complain("rejection", String(event.reason)));
  const { error } = console;
  console.error = (...words) => {
    complain("console", words.map(String).join(" "));
    error.apply(console, words);
  };

  // :where counts for nothing, so every rule of the page wins.
  const rules = `
    :where([data-symbol-state="there"]) {
      display: inline-grid;
      place-content: center;
      place-items: center;
      flex: none;
    }
    [data-symbol-state="there"] > * { display: none !important; }
    :where([data-symbol-state="there"])::before {
      content: "";
      width: var(--symbol-wide);
      height: var(--symbol-high);
      margin: var(--symbol-margin);
      background: currentColor;
      -webkit-mask: var(--symbol-picture) 0 0 / 100% 100% no-repeat;
      mask: var(--symbol-picture) 0 0 / 100% 100% no-repeat;
    }
    :where([data-symbol-state="there"][data-symbol-look="multicolor"])::before {
      background: var(--symbol-picture) 0 0 / 100% 100% no-repeat;
      -webkit-mask: none;
      mask: none;
    }`;

  const wish = (element) => {
    const style = getComputedStyle(element);
    const given = (name) =>
      element.getAttribute(`data-symbol-${name}`) || style.getPropertyValue(`--symbol-${name}`).trim();
    return {
      name: element.getAttribute("data-symbol"),
      size: Number.parseFloat(given("size") || style.fontSize),
      weight: words[given("weight")] ?? Number.parseFloat(given("weight") || style.fontWeight),
      scale: given("scale") || "medium",
      rendering: given("rendering") || "monochrome",
      pixels: devicePixelRatio,
    };
  };
  const words = {
    ultralight: 100, thin: 200, light: 300, regular: 400, medium: 500,
    semibold: 600, bold: 700, heavy: 800, black: 900,
  };

  const put = (element, answer, asked) => {
    const { style, dataset } = element;
    if (dataset.symbolState !== answer.state) dataset.symbolState = answer.state;
    if (answer.state !== "there") {
      missing.add(answer.name);
      return;
    }
    const [wide, high] = answer.size;
    const [left, top, inside, down] = answer.place;
    dataset.symbolLook = asked.rendering;
    style.setProperty("--symbol-picture", `url("${answer.picture}")`);
    style.setProperty("--symbol-wide", `${wide}px`);
    style.setProperty("--symbol-high", `${high}px`);
    // Only its alignment rectangle takes room, as in AppKit.
    style.setProperty(
      "--symbol-margin",
      `${-top}px ${left + inside - wide}px ${top + down - high}px ${-left}px`,
    );
  };

  const load = async (asked) => {
    const address = `/-/symbols?ask=${encodeURIComponent(JSON.stringify(asked))}`;
    const answers = await (await fetch(address)).json();
    await Promise.all(
      answers.map(async (answer) => {
        if (!answer.picture) return;
        const picture = new Image();
        picture.src = answer.picture;
        await picture.decode().catch(() => complain("symbol", `${answer.name} is no picture`));
      }),
    );
    return answers;
  };

  /** Asks for all symbols on the page that are new or have changed. */
  const follow = async () => {
    const fresh = new Map();
    const all = [...document.querySelectorAll("[data-symbol]")].map((element) => {
      const asked = wish(element);
      const key = JSON.stringify(asked);
      if (!known.has(key)) fresh.set(key, asked);
      return [element, key, asked];
    });
    if (fresh.size > 0) {
      open += 1;
      try {
        const answers = await load([...fresh.values()]);
        [...fresh.keys()].forEach((key, at) => known.set(key, answers[at]));
      } catch (problem) {
        complain("symbols", String(problem));
      }
      open -= 1;
      last = performance.now();
    }
    for (const [element, key, asked] of all) {
      const answer = known.get(key);
      if (!answer || element.dataset.symbolKey === key) continue;
      element.dataset.symbolKey = key;
      put(element, answer, asked);
      last = performance.now();
    }
  };

  let waits = false;
  const soon = () => {
    if (waits) return;
    waits = true;
    // Before the next frame is drawn, and also in a window that draws none.
    const go = () => {
      if (!waits) return;
      waits = false;
      void follow();
    };
    requestAnimationFrame(go);
    setTimeout(go, 50);
  };

  main.camera = {
    problems,
    /** Asks for symbols without any element, for pages that place them on their own. */
    ask: load,
    /** What the photographer wants to know. */
    state: () => ({
      ready: document.readyState === "complete" && open === 0 && !waits && document.fonts.status === "loaded",
      quiet: performance.now() - last,
      symbols: document.querySelectorAll('[data-symbol-state="there"]').length,
      marked: document.querySelectorAll("[data-symbol]").length,
      missing: [...missing],
      problems,
      wide: innerWidth,
      high: innerHeight,
      pixels: devicePixelRatio,
      title: document.title,
      font: getComputedStyle(document.body).fontFamily,
    }),
    /** The look that the launcher decided, for the interface with its fake core and
     * for any other page. */
    show(look) {
      const root = document.documentElement;
      if (main.fake?.notify) {
        main.fake.notify("window.look-changed", { look });
      } else {
        root.dataset.theme = look.theme;
        root.dataset.material = look.material;
      }
      root.style.colorScheme = look.theme;
      soon();
      return true;
    },
    /** The middle of something on the page. */
    find(selector) {
      const box = document.querySelector(selector)?.getBoundingClientRect();
      return box ? [box.x + box.width / 2, box.y + box.height / 2] : null;
    },
  };

  const start = () => {
    const sheet = document.createElement("style");
    sheet.textContent = rules;
    document.head.prepend(sheet);
    new MutationObserver((changes) => {
      const own = ["data-symbol-state", "data-symbol-key", "data-symbol-look"];
      if (changes.some(({ type, attributeName }) => type !== "attributes" || !own.includes(attributeName))) {
        soon();
      }
    }).observe(document.documentElement, {
      subtree: true,
      childList: true,
      attributes: true,
      attributeFilter: [
        "class", "data-symbol", "data-symbol-size", "data-symbol-weight", "data-symbol-scale",
        "data-symbol-rendering", "data-theme", "data-selected", "aria-selected",
      ],
    });
    void follow();
    main.document.fonts.ready.then(soon);
  };
  if (document.head) start();
  else addEventListener("DOMContentLoaded", start);
})();
