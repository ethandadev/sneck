import type { Sent } from "@sneck/contracts";
import { useLayoutEffect } from "react";
import { isCalm } from "../core/system";
import { tokenPixels } from "../kit/measure";
import { crossingClass } from "../kit/Leave";

/** Moves the marked words over the line once, when they really leave. */
export function useCrossing(
  crossing: { id: number; sent: Sent } | undefined,
  isHere: (sent: Sent) => boolean,
  onEnd: () => void,
): void {
  useLayoutEffect(() => {
    if (!crossing) return;
    const words = isHere(crossing.sent)
      ? [...document.querySelectorAll<HTMLElement>("[data-leaves]")]
      : [];
    const outside = tokenPixels("--sneck-window-outside");
    const length = tokenPixels(isCalm() ? "--sneck-motion-reduced" : "--sneck-motion-cross");
    const moving = words.flatMap((from) => {
      const { left, top, width } = from.getBoundingClientRect();
      const text = from.dataset.leaves || from.textContent;
      if (!text || width === 0) return [];
      const copy = document.createElement("span");
      copy.className = crossingClass;
      copy.textContent = text;
      copy.ariaHidden = "true";
      copy.style.left = `${left}px`;
      copy.style.top = `${top}px`;
      document.body.append(copy);
      const way = window.innerWidth - outside - left;
      const steps = isCalm()
        ? [{ opacity: 1 }, { opacity: 0 }]
        : [{ transform: "none" }, { transform: `translateX(${way}px)` }];
      const animation = copy.animate(steps, { duration: length, easing: "ease-in" });
      const end = () => copy.remove();
      animation.addEventListener("finish", end);
      animation.addEventListener("cancel", end);
      return [animation];
    });
    const timer = setTimeout(onEnd, length);
    return () => {
      clearTimeout(timer);
      for (const animation of moving) animation.cancel();
    };
    // Once for each time that something leaves.
  }, [crossing?.id]);
}
