declare global {
  /** The last order that is on the screen. The app asks for it. */
  var done: number;
}

const frame = () => new Promise((next) => requestAnimationFrame(next));
const wait = (ms: number) => new Promise((next) => setTimeout(next, ms));

/** Remembers the order once it is drawn. A window that is not on the screen
 * draws no frames, so there it is enough that the work is done. */
export async function finish(order: number): Promise<void> {
  await document.fonts.ready;
  await Promise.race([frame().then(frame), wait(400)]);
  globalThis.done = order;
}

globalThis.done = 0;
