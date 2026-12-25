import "./strip.css";

declare global {
  /** How often the button was pressed. The app asks for it. */
  var presses: number;
}

globalThis.presses = 0;
document.querySelector("button")?.addEventListener("click", () => {
  globalThis.presses += 1;
});
