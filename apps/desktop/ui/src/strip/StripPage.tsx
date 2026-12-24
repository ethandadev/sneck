import type { ShowStrip, UndoOffer } from "@sneck/contracts";
import { useEffect, useState } from "react";
import type { Link } from "../core/link";
import { Peer, problemOf } from "../core/peer";
import { explain } from "../core/problem";
import { followLauncher, useSurroundings } from "../core/system";
import { UNDONE, UndoStrip } from "../kit/Strip";

interface Shown {
  id: number;
  text: string;
  undo?: UndoOffer | undefined;
  isUndoing?: boolean;
  error?: string | undefined;
}

/** Says how something went after the launcher was hidden. It never takes the
 * keyboard, and it is empty when there is nothing to say. */
export function StripPage({ link }: { link: Link }) {
  const [peer] = useState(() => {
    const mine = new Peer(link);
    followLauncher(mine);
    return mine;
  });
  const [shown, setShown] = useState<Shown>();
  const surroundings = useSurroundings();

  useEffect(() => {
    let count = 0;
    const show = ({ message, undo }: ShowStrip) => {
      count += 1;
      setShown({ id: count, text: message, undo: undo ?? undefined });
    };
    const stop = peer.on("strip.show", show);
    // Nobody looks at this window before there is a message, so there is
    // nothing to show if it cannot reach the launcher.
    peer.start().catch((problem: unknown) => console.error("No messages", problemOf(problem)));
    return stop;
  }, [peer]);

  if (!shown) return <div className="strip-window" />;
  const { id, text, undo, isUndoing, error } = shown;
  // A newer message stays, however the undo of this one goes.
  const change = (next: Partial<Shown>) =>
    setShown((now) => (now?.id === id ? { ...now, isUndoing: false, error: undefined, ...next } : now));
  const takeBack = async (offer: UndoOffer) => {
    change({ isUndoing: true });
    // The end of it, with nothing left to press.
    const end = (words: string) => change({ id: id + 0.5, text: words, undo: undefined });
    try {
      const started = await peer.request("operation.undo", { id: offer.id });
      // This window cannot ask, so nothing was taken back.
      if (started.kind === "needs-confirm") end("This cannot be undone from here");
      else end(started.message ?? UNDONE);
    } catch (problem) {
      const { title, detail, mayRetry } = explain(problemOf(problem), surroundings);
      const words = detail ? `${title}. ${detail}` : title;
      if (mayRetry) change({ error: words });
      else end(words);
    }
  };
  return (
    <div className="strip-window">
      <UndoStrip
        key={id}
        text={text}
        undoing={isUndoing}
        error={error}
        onUndo={undo && (() => void takeBack(undo))}
        onEnd={() => setShown(undefined)}
      />
    </div>
  );
}
