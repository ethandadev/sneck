const focusable =
  "input:not(:disabled), textarea, button, a[href], [tabindex='0'], [role='listbox'][tabindex]";

/** Moves the keyboard to the next control of something that lies on top, and
 * from its last one to the first, so that it never gets behind it. */
export function moveWithin(box: HTMLElement | null, step: 1 | -1): void {
  const all = [...(box?.querySelectorAll<HTMLElement>(focusable) ?? [])];
  const now = all.findIndex((one) => one === document.activeElement);
  const from = now === -1 && step === -1 ? 0 : now;
  all[(from + step + all.length) % all.length]?.focus();
}

/** Moves the keyboard to the next part of the window, such as from the search
 * field to the actions at the bottom. Parts say so with `data-part`. */
export function movePart(step: 1 | -1): boolean {
  const parts = [...document.querySelectorAll<HTMLElement>("[data-part]")].filter(
    (part) => !part.closest("[inert]") && part.querySelector(focusable),
  );
  if (parts.length === 0) return false;
  // A part can stand inside of another one, and then the inner one counts.
  const now = parts.findLastIndex((part) => part.contains(document.activeElement));
  const next = parts[(now + step + parts.length) % parts.length];
  next?.querySelector<HTMLElement>(focusable)?.focus();
  return true;
}
