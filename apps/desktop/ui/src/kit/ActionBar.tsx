import type { Reach } from "@sneck/contracts";
import type { ReactNode } from "react";
import { useIsCovered } from "../keys/desk";
import { Bar, ReachSign } from "./Bar";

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
  const isCovered = useIsCovered();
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
      {isCovered ? (
        <span className="rows-outline" />
      ) : (
        <Bar reach={reach} tone={isDanger ? "danger" : "ink"} />
      )}
      <span
        className="action-words"
        data-reach={isCovered ? undefined : reach}
        data-covered={isCovered || undefined}
        data-danger={isDanger || undefined}
      >
        <span className="action-title">{title}</span>
        <span className="action-keys">{isWorking ? "Working" : keys}</span>
      </span>
      {isCovered && (
        <span className="row-outside">
          <ReachSign reach={reach} />
        </span>
      )}
    </button>
  );
}
