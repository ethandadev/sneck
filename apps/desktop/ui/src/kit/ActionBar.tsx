import type { Reach } from "@sneck/contracts";
import type { ReactNode } from "react";
import { Bar } from "./Bar";

/** The one main action of a page, drawn as the bar that shows how far it
 * reaches. */
export function ActionBar({
  title,
  keys,
  reach,
  isDanger = false,
  isWorking = false,
  onPress,
}: {
  title: string;
  /** The key that does the same. */
  keys: ReactNode;
  reach: Reach;
  isDanger?: boolean;
  isWorking?: boolean;
  onPress: () => void;
}) {
  return (
    <button
      type="button"
      tabIndex={0}
      className="action-bar"
      aria-disabled={isWorking || undefined}
      aria-busy={isWorking || undefined}
      onClick={() => {
        if (!isWorking) onPress();
      }}
    >
      <Bar reach={reach} tone={isDanger ? "danger" : "ink"} />
      <span className="action-words" data-reach={reach} data-danger={isDanger || undefined}>
        <span className="action-title">{title}</span>
        <span className="action-keys">{isWorking ? "Working" : keys}</span>
      </span>
    </button>
  );
}
