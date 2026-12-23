import type { Tone } from "@sneck/contracts";
import { CircleAlert, CircleCheck, Info, LoaderCircle, TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";
import { Icon } from "./Icon";

const icons = {
  plain: Info,
  success: CircleCheck,
  warning: TriangleAlert,
  danger: CircleAlert,
  working: LoaderCircle,
};
const words = {
  plain: undefined,
  success: "Done:",
  warning: "Warning:",
  danger: "Error:",
  working: "Working:",
};

/** An icon and words that say how serious something is. The color never says it
 * alone, and a screen reader gets the word. */
export function ToneSign({ tone }: { tone: Tone | "working" }) {
  return (
    <span className="tone" data-tone={tone}>
      <Icon of={icons[tone]} spins={tone === "working"} />
      {words[tone] && <span className="unseen">{words[tone]} </span>}
    </span>
  );
}

/** One line in the middle of other things. */
export function Notice({ tone, children }: { tone: Tone; children: ReactNode }) {
  return (
    <p className="notice" data-tone={tone}>
      <ToneSign tone={tone} />
      <span className="notice-words">{children}</span>
    </p>
  );
}
