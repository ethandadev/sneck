import { useEffect, useState } from "react";

import { app, on } from "./bridge";

function useClicks() {
  const [clicks, setClicks] = useState(0);
  useEffect(() => {
    const click = (event: PointerEvent) => {
      setClicks((before) => before + 1);
      void app.clicked(event.clientX, event.clientY);
    };
    addEventListener("pointerdown", click);
    return () => removeEventListener("pointerdown", click);
  }, []);
  return clicks;
}

/** The small window that should get the clicks. */
export function Below() {
  const clicks = useClicks();
  useEffect(() => void app.ready(), []);
  return (
    <main className="below">
      <h1>Clicks belong here</h1>
      <p>{clicks} of 5 arrived</p>
    </main>
  );
}

/** Covers the screen and must not get any click. */
export function Above() {
  useClicks();
  useEffect(() => {
    const events = on("measure", () => {
      const moves = document
        .getAnimations()
        .some(
          ({ effect }) =>
            effect instanceof KeyframeEffect && effect.getKeyframes().some((frame) => "transform" in frame),
        );
      void app.overlay({
        width: innerWidth,
        height: innerHeight,
        ratio: devicePixelRatio,
        reduced: matchMedia("(prefers-reduced-motion: reduce)").matches,
        moves,
      });
    });
    void events.listening.then(app.ready);
    return events.stop;
  }, []);
  return <div className="above" />;
}
