import type { OverlayRequest } from "@sneck/contracts";
import { type CSSProperties, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Link } from "../core/link";
import { Peer, problemOf } from "../core/peer";
import { followLauncher } from "../core/system";
import { Drawing } from "../view/Drawings";
import { crossingPlace, progress } from "./place";

/** A drawing over the whole screen. Clicks pass through its window, and the
 * launcher closes it when the time is over. */
export function OverlayPage({ link }: { link: Link }) {
  const [peer] = useState(() => {
    const mine = new Peer(link);
    followLauncher(mine);
    return mine;
  });
  const [drawn, setDrawn] = useState<{ request: OverlayRequest; since: number }>();
  useEffect(() => {
    const stop = peer.on("overlay.draw", ({ overlay }) =>
      setDrawn({ request: overlay, since: performance.now() }),
    );
    // It stays empty then, and the launcher closes it all the same.
    peer.start().catch((problem: unknown) => console.error("No drawing", problemOf(problem)));
    return stop;
  }, [peer]);
  return drawn ? <Moving key={drawn.since} {...drawn} /> : null;
}

function Moving({ request, since }: { request: OverlayRequest; since: number }) {
  const box = useRef<HTMLDivElement>(null);
  const [part, setPart] = useState(() => progress(request, 0));
  const { crosses, drawing } = request;
  useLayoutEffect(() => {
    let frame = 0;
    const step = () => {
      const now = progress(request, performance.now() - since);
      setPart(now);
      if (box.current && crosses) {
        const place = crossingPlace(now, window.innerWidth, crosses.width);
        box.current.style.transform = `translateX(${place}px)`;
      }
      if (performance.now() - since < request.length_ms && request.motion.kind !== "still") {
        frame = requestAnimationFrame(step);
      }
    };
    step();
    return () => cancelAnimationFrame(frame);
  }, [request, since, crosses]);
  const size = crosses && { "--width": `${crosses.width}px`, "--height": `${crosses.height}px` };
  return (
    <div
      ref={box}
      className={crosses ? "overlay overlay-crossing" : "overlay"}
      style={(size ?? undefined) as CSSProperties | undefined}
      aria-hidden
    >
      <Drawing name={drawing} values={{ part: Math.round(part * 1000) }} />
    </div>
  );
}
