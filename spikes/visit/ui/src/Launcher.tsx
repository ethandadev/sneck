import { useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";

import { app, on } from "./bridge";

/** The window that the hotkey opens. It reports when it is drawn and what is typed. */
export function Launcher() {
  const [round, setRound] = useState(0);
  const [text, setText] = useState("");
  const field = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const events = on("opened", (opened) => {
      flushSync(() => {
        setRound(opened.round);
        setText("");
      });
      field.current?.focus();
      // The first callback runs right before the next frame is drawn, and the
      // message arrives right after it.
      requestAnimationFrame(() => {
        const { port1, port2 } = new MessageChannel();
        port1.onmessage = () => {
          port1.close();
          void app.drawn(opened.round);
        };
        port2.postMessage(null);
      });
    });
    void events.listening.then(app.ready);
    return events.stop;
  }, []);

  return (
    <main className="launcher">
      <input
        ref={field}
        aria-label="Test field"
        autoComplete="off"
        spellCheck={false}
        value={text}
        onChange={(event) => {
          setText(event.target.value);
          void app.typed(round, event.target.value);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.nativeEvent.isComposing) void app.entered(round);
        }}
      />
      <p>{round === 0 ? "Found the window. The test starts now." : `Hands off, please. Round ${round}.`}</p>
    </main>
  );
}
