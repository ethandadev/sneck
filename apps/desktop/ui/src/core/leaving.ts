// What a field says when it is left can move everything below it. If a press
// made it lose the keyboard, the pointer is still down, and what it was meant
// for would move away from under it.

let isDown = false;
const waiting = new Set<() => void>();

window.addEventListener("pointerdown", () => (isDown = true), { capture: true });
for (const end of ["pointerup", "pointercancel"]) {
  window.addEventListener(
    end,
    () => {
      isDown = false;
      // After the click, which comes right behind it.
      setTimeout(settleLeaving);
    },
    { capture: true },
  );
}

/** Does what belongs to leaving a field: at once, or after the press that is
 * going on. */
export function whenLeaving(what: () => void): void {
  if (isDown) waiting.add(what);
  else what();
}

/** Does all of it now, because something needs what the fields hold. */
export function settleLeaving(): void {
  const all = [...waiting];
  waiting.clear();
  for (const what of all) what();
}
