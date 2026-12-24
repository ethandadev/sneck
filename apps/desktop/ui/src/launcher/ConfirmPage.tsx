import { useEffect } from "react";
import { CallFacts, namedTargets } from "../approval/Facts";
import { explain } from "../core/problem";
import { useSurroundings } from "../core/system";
import { Choices } from "../kit/Choices";
import { Notice } from "../kit/Message";
import { ScrollText } from "../kit/ScrollText";
import type { Asking } from "./launcher";

/** Shows exactly what would happen and waits for a second press or a hold. */
export function ConfirmPage({
  asking,
  onShown,
  onHold,
  onConfirm,
  onLeave,
}: {
  asking: Asking;
  onShown: () => void;
  onHold: (held: boolean) => void;
  onConfirm: () => void;
  onLeave: () => void;
}) {
  const { prepared, isBusy, problem } = asking;
  const { call, reach, hold_ms } = prepared;
  const surroundings = useSurroundings();
  const destroys = call.risk === "destroy";
  // Two frames later it is really painted.
  useEffect(() => {
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(onShown);
    });
    return () => cancelAnimationFrame(frame);
    // Once for each call.
  }, [prepared.id]);

  const title = call.confirm ?? call.does;
  return (
    <div className="question" role="dialog" aria-label={title}>
      <ScrollText label="What it does">
        <h2 className="head-title">{title}</h2>
        <dl className="call">
          <CallFacts call={call} heading={title} />
        </dl>
        {problem && <Notice tone="warning">{explain(problem, surroundings).title}</Notice>}
      </ScrollText>
      <Choices
        place="confirm"
        label="Go on or go back"
        startAt="yes"
        busy={isBusy ? "yes" : undefined}
        choices={[
          {
            id: "yes",
            title: titleOf(hold_ms != null, destroys, namedTargets(call)),
            reach,
            holdMs: hold_ms ?? undefined,
            ...(destroys ? { tone: "danger" as const } : {}),
          },
          { id: "no", title: "Go back and change nothing", reach: "here", key: "Esc" },
        ]}
        onHold={onHold}
        onChoose={(choice) => (choice === "yes" ? onConfirm() : onLeave())}
        onLeave={onLeave}
      />
    </div>
  );
}

function titleOf(isHeld: boolean, destroys: boolean, what: string): string {
  if (!isHeld) return "Yes, go on";
  return destroys ? `Hold to destroy ${what}` : "Hold to go on";
}
