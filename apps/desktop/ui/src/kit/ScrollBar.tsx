import {
  type PointerEvent,
  type RefObject,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
} from "react";
import { tokenPixels } from "./measure";

/** The bar of a box that scrolls, beside it in a `.scroll`. The one of the
 * browser always stands at the edge of its box. For a list that is the strip
 * outside, where nothing of this computer belongs. This one stands left of the
 * line, in room that every page keeps free. Keys and the wheel scroll as ever. */
export function ScrollBar({ of }: { of: RefObject<HTMLElement | null> }) {
  const track = useRef<HTMLDivElement>(null);
  const thumb = useRef<HTMLDivElement>(null);
  /** Where in the thumb the pointer holds it. */
  const grip = useRef<number>(undefined);

  const place = useCallback(() => {
    if (!of.current || !track.current || !thumb.current) return;
    const { scrollHeight, clientHeight, scrollTop } = of.current;
    const rest = scrollHeight - clientHeight;
    track.current.hidden = rest <= 1;
    const room = track.current.clientHeight;
    const size = Math.max(tokenPixels("--sneck-target"), (room * clientHeight) / scrollHeight);
    const { style } = thumb.current;
    style.setProperty("--thumb", `${size}px`);
    style.setProperty("--at", `${((room - size) * scrollTop) / Math.max(1, rest)}px`);
  }, [of]);

  useLayoutEffect(place);
  useEffect(() => {
    const box = of.current;
    if (!box) return;
    box.addEventListener("scroll", place, { passive: true });
    return () => box.removeEventListener("scroll", place);
  }, [of, place]);
  // What is in it can grow by itself, such as a field while someone types.
  useEffect(() => {
    const box = of.current;
    if (!box) return;
    const observer = new ResizeObserver(place);
    for (const element of [box, ...box.children]) observer.observe(element);
    return () => observer.disconnect();
  });

  const drag = ({ clientY }: PointerEvent) => {
    if (grip.current === undefined || !of.current || !track.current || !thumb.current) return;
    const { top, height } = track.current.getBoundingClientRect();
    const free = height - thumb.current.offsetHeight;
    const part = (clientY - top - grip.current) / Math.max(1, free);
    of.current.scrollTop = part * (of.current.scrollHeight - of.current.clientHeight);
  };
  const letGo = () => {
    grip.current = undefined;
  };
  return (
    <div
      ref={track}
      className="scroll-bar"
      aria-hidden
      hidden
      // The keyboard stays where it is.
      onMouseDown={(event) => event.preventDefault()}
      onPointerDown={(event) => {
        if (event.button !== 0 || !thumb.current) return;
        event.currentTarget.setPointerCapture(event.pointerId);
        const { top, bottom, height } = thumb.current.getBoundingClientRect();
        const isOnThumb = event.clientY >= top && event.clientY <= bottom;
        grip.current = isOnThumb ? event.clientY - top : height / 2;
        drag(event);
      }}
      onPointerMove={drag}
      onPointerUp={letGo}
      onPointerCancel={letGo}
    >
      <div ref={thumb} className="scroll-thumb" />
    </div>
  );
}
