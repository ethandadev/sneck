import { type RefObject, useCallback, useEffect, useRef } from "react";
import { isCalm } from "../core/system";

// The launcher measures the time by its own clock, so the bar is full a little
// later than that.
const MARGIN_MS = 60;

export interface Hold {
  /** Grows while it is held. */
  fill: RefObject<HTMLSpanElement | null>;
  /** `by` is a key as `KeyboardEvent.key` calls it, or `pointer`. */
  start(by: string, choice: string, length: number): void;
  release(): void;
  isHeld(): boolean;
}

/** Tells apart a complete hold and one that was let go. Its progress follows
 * the clock, so a busy window never makes it shorter. */
export function useHold(
  onChange: (held: boolean) => void,
  onComplete: (choice: string) => void,
): Hold {
  const fill = useRef<HTMLSpanElement>(null);
  const held = useRef<{ by: string; frame: number }>(undefined);
  const latest = useRef({ onChange, onComplete });
  useEffect(() => {
    latest.current = { onChange, onComplete };
  });

  const show = useCallback((part: number, isReleased: boolean) => {
    if (!fill.current) return;
    fill.current.toggleAttribute("data-released", isReleased);
    // Reduced motion fills it in four steps.
    const shown = isCalm() ? Math.floor(part * 4) / 4 : part;
    fill.current.style.transform = `translateX(${(shown - 1) * 100}%)`;
  }, []);

  const release = useCallback(() => {
    if (!held.current) return;
    cancelAnimationFrame(held.current.frame);
    held.current = undefined;
    show(0, true);
    latest.current.onChange(false);
  }, [show]);

  const start = useCallback(
    (by: string, choice: string, length: number) => {
      if (held.current) return;
      const since = performance.now();
      const step = () => {
        if (!held.current) return;
        const part = Math.min(1, (performance.now() - since) / (length + MARGIN_MS));
        show(part, false);
        if (part < 1) {
          held.current.frame = requestAnimationFrame(step);
          return;
        }
        held.current = undefined;
        latest.current.onComplete(choice);
      };
      held.current = { by, frame: requestAnimationFrame(step) };
      latest.current.onChange(true);
    },
    [show],
  );

  useEffect(() => {
    const keyUp = (event: KeyboardEvent) => {
      if (event.key === held.current?.by) release();
    };
    // Letting go outside the window is not reported, so leaving it ends the hold.
    window.addEventListener("keyup", keyUp);
    window.addEventListener("blur", release);
    document.addEventListener("visibilitychange", release);
    return () => {
      window.removeEventListener("keyup", keyUp);
      window.removeEventListener("blur", release);
      document.removeEventListener("visibilitychange", release);
      release();
    };
  }, [release]);

  return { fill, start, release, isHeld: () => held.current !== undefined };
}
