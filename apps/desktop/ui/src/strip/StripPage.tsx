import { useSyncExternalStore } from "react";
import { explain } from "../core/problem";
import { useSurroundings } from "../core/system";
import { UndoStrip } from "../kit/Strip";
import type { Strip } from "./strip";

/** Says how something went after the launcher was hidden. It never takes the
 * keyboard, and it is empty when there is nothing to say. */
export function StripPage({ strip }: { strip: Strip }) {
  const shown = useSyncExternalStore(strip.subscribe, strip.current);
  const surroundings = useSurroundings();
  if (!shown) return <div className="strip-window" />;
  const { id, message, undo, offer, isUndoing, problem } = shown;
  const failure = problem && explain(problem, surroundings);
  return (
    <div className="strip-window">
      <UndoStrip
        key={id}
        text={message}
        undoing={isUndoing}
        error={failure && [failure.title, failure.detail].filter(Boolean).join(". ")}
        onUndo={undo && (failure?.mayRetry ?? true) ? () => void strip.undo() : undefined}
        buttons={offer?.buttons.map(({ title, on_press }) => ({
          title,
          onPress: () => strip.end(on_press),
        }))}
        onEnd={() => strip.end()}
      />
    </div>
  );
}
