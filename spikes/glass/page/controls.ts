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
