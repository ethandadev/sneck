import type { ShowStrip, UndoOffer } from "@sneck/contracts";
import { useEffect, useState } from "react";
import type { Link } from "../core/link";
import { Peer, problemOf } from "../core/peer";
import { explain } from "../core/problem";
import { useSurroundings } from "../core/system";
import { UndoStrip } from "../kit/Strip";

interface Shown {
  id: number;
  text: string;
  undo: UndoOffer | undefined;
}

/** Says how something went after the launcher was hidden. It never takes the
 * keyboard, and it is empty when there is nothing to say. */
export function StripPage({ link }: { link: Link }) {
  const [peer] = useState(() => new Peer(link));
  const [shown, setShown] = useState<Shown>();
  const [undoing, setUndoing] = useState(false);
  const [error, setError] = useState<string>();
  const surroundings = useSurroundings();

  useEffect(() => {
    let count = 0;
    const show = ({ message, undo }: ShowStrip) => {
      count += 1;
      setUndoing(false);
      setError(undefined);
      setShown({ id: count, text: message, undo: undo ?? undefined });
    };
    const stop = peer.on("strip.show", show);
    // Nobody looks at this window before there is a message, so there is
    // nothing to show if it cannot reach the launcher.
    peer.start().catch((problem: unknown) => console.error("No messages", problemOf(problem)));
    return stop;
  }, [peer]);

  if (!shown) return <div className="strip-window" />;
  const { undo } = shown;
  return (
    <div className="strip-window">
      <UndoStrip
        key={shown.id}
        text={shown.text}
        undoing={undoing}
        error={error}
        onUndo={
          undo &&
          (() => {
            setUndoing(true);
            setError(undefined);
            peer
              .request("operation.undo", { id: undo.id })
              .then((started) => {
                const message = started.kind === "needs-confirm" ? undefined : started.message;
                setShown({ id: shown.id + 0.5, text: message ?? "It is as it was before", undo: undefined });
              })
              .catch((problem: unknown) => {
                setError(explain(problemOf(problem), surroundings).title);
              })
              .finally(() => setUndoing(false));
          })
        }
        onEnd={() => setShown(undefined)}
      />
    </div>
  );
}
