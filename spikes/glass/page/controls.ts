/** How the two pieces at the bottom are drawn. "native" leaves them to AppKit. */
export type Controls = "none" | "fill" | "page-glass" | "page-blur" | "native";

/** The glass effects in WebKit's own list of CSS values. */
const effects = ["", "-clear", "-subdued", "-media-controls", "-media-controls-subdued"].map(
  (end) => `-apple-system-glass-material${end}`,
);

function piece(kind: string, ...inside: (Node | string)[]): HTMLElement {
  const element = document.createElement("div");
  element.className = `piece piece-${kind}`;
  const ground = document.createElement("span");
  ground.className = "piece-ground";
  element.append(ground, ...inside);
  return element;
}

function words(text: string, quiet = false): HTMLElement {
  const element = document.createElement("span");
  element.className = quiet ? "piece-words piece-quiet" : "piece-words";
  element.textContent = text;
  return element;
}

/** Three dots, drawn here so that the test needs no icons. */
function dots(): SVGElement {
  const space = "http://www.w3.org/2000/svg";
  const picture = document.createElementNS(space, "svg");
  picture.setAttribute("viewBox", "0 0 20 20");
  for (const x of [4, 10, 16]) {
    const dot = document.createElementNS(space, "circle");
    dot.setAttribute("cx", String(x));
    dot.setAttribute("cy", "10");
    dot.setAttribute("r", "1.5");
    picture.append(dot);
  }
  return picture;
}

/** A stand-in for the real controls, which the design decides. */
export function makeControls(): HTMLElement {
  const both = document.createElement("div");
  both.className = "pieces";
  both.append(
    piece("round", dots()),
    piece("capsule", words("Open, Enter"), words("More, Tab", true)),
  );
  return both;
}

/** One piece for each effect, so that a picture shows which of them WebKit
 * really draws. */
export function makeSwatches(): HTMLElement {
  const all = document.createElement("div");
  all.className = "swatches";
  for (const effect of effects) {
    const one = piece("swatch", words(effect.replace("-apple-system-glass-", "")));
    one.querySelector<HTMLElement>(".piece-ground")?.style.setProperty("-apple-visual-effect", effect);
    all.append(one);
  }
  all.hidden = true;
  return all;
}
