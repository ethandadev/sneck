import { type CSSProperties, type ReactNode, type RefObject, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { tokenPixels } from "./measure";

interface Place {
  left: number;
  width: number;
  /** One of the two, whichever side has more room. */
  top?: number;
  bottom?: number;
  room: number;
}

/** Lies over the window next to what opened it, and always inside the window.
 * It closes when anything outside it is pressed. */
export function Popup({
  anchor,
  wide = false,
  onClose,
  children,
}: {
  anchor: RefObject<HTMLElement | null>;
  /** Has a search field, so it needs the full width of a menu. */
  wide?: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState<Place>();
  const close = useRef(onClose);
  useLayoutEffect(() => {
    close.current = onClose;
  });

  useLayoutEffect(() => {
    const edge = tokenPixels("--sneck-space-2");
    const gap = tokenPixels("--sneck-space-1");
    let at: number | undefined;
    const put = () => {
      const from = anchor.current?.getBoundingClientRect();
      if (!from) return;
      at = from.top;
      const most = window.innerWidth - 2 * edge;
      const least = tokenPixels(wide ? "--sneck-width-menu" : "--sneck-width-side");
      const width = Math.min(most, Math.max(from.width, least));
      const fits = from.left + width <= window.innerWidth - edge;
      const left = Math.max(edge, fits ? from.left : from.right - width);
      const below = window.innerHeight - from.bottom - gap - edge;
      const above = from.top - gap - edge;
      setPlace(
        below >= Math.min(320, above)
          ? { left, width, top: from.bottom + gap, room: below }
          : { left, width, bottom: window.innerHeight - from.top + gap, room: above },
      );
    };
    put();
    window.addEventListener("resize", put);
    // Scrolling moves the anchor away. The news of a scroll from just before it
    // opened can come late, and then nothing moved.
    const scrolled = () => {
      if (anchor.current?.getBoundingClientRect().top !== at) close.current();
    };
    const pressed = (event: PointerEvent) => {
      const target = event.target as Node;
      if (!box.current?.contains(target) && !anchor.current?.contains(target)) close.current();
    };
    window.addEventListener("scroll", scrolled, { capture: true });
    window.addEventListener("pointerdown", pressed, { capture: true });
    return () => {
      window.removeEventListener("resize", put);
      window.removeEventListener("scroll", scrolled, { capture: true });
      window.removeEventListener("pointerdown", pressed, { capture: true });
    };
  }, [anchor, wide]);

  if (!place) return null;
  const px = (value: number | undefined) => (value === undefined ? "auto" : `${value}px`);
  const style = {
    "--left": px(place.left),
    "--top": px(place.top),
    "--bottom": px(place.bottom),
    "--width": px(place.width),
    "--room": px(place.room),
  } as CSSProperties;
  return createPortal(
    <div ref={box} className="popup" style={style}>
      {children}
    </div>,
    document.body,
  );
}
