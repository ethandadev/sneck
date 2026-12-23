import type { Reach } from "@sneck/contracts";
import { ArrowUpRight, CircleQuestionMark } from "lucide-react";
import { LeaveArrow } from "./Leave";
import { Icon } from "./Icon";

/** The heavy line. Left of it is this computer. Dashed where Sneck cannot see
 * what crosses it. */
export function Line({ dashed = false }: { dashed?: boolean }) {
  return <div className="line" data-dashed={dashed || undefined} aria-hidden />;
}

/** The solid bar. Its length says how far Enter reaches. */
export function Bar({
  reach,
  eases = false,
  tone = "ink",
  state,
}: {
  reach: Reach;
  /** Only after a single arrow press. */
  eases?: boolean;
  tone?: "ink" | "danger";
  state?: "hovered" | "pressed" | undefined;
}) {
  return (
    <span className="bar" data-reach={reach} data-tone={tone} data-state={state} aria-hidden>
      <span className="bar-track">
        <span className="bar-ink" data-eases={eases || undefined} />
      </span>
      {reach === "outside" && (
        <>
          <span className="bar-gap" />
          <span
            className="bar-outside leave-piece"
            data-hovered={state === "hovered" || undefined}
            data-pressed={state === "pressed" || undefined}
          >
            <Icon of={ArrowUpRight} />
          </span>
        </>
      )}
      {reach === "unseen" && (
        <>
          <span className="bar-gap" />
          <span className="bar-outside bar-unseen">
            <Icon of={CircleQuestionMark} />
          </span>
        </>
      )}
    </span>
  );
}

/** What a row that is not selected shows on the other side of the line. */
export function ReachSign({ reach }: { reach: Reach }) {
  if (reach === "outside") return <LeaveArrow />;
  if (reach !== "unseen") return null;
  return (
    <span className="unseen-sign">
      <Icon of={CircleQuestionMark} />
    </span>
  );
}
