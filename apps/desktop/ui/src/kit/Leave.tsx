import { ArrowUpRight } from "lucide-react";
import type { ReactNode } from "react";
import { Icon } from "./Icon";

/** The arrow beside something that leaves the computer when it runs. */
export function LeaveArrow() {
  return (
    <span className="leave-arrow">
      <Icon of={ArrowUpRight} />
    </span>
  );
}

/** Words that leave the computer. They cross the line when they really do. */
export function LeaveMark({ children }: { children: ReactNode }) {
  return (
    <span className="leave-mark" data-leaves="">
      {children}
    </span>
  );
}

/** For the words while they cross the line. */
export const crossingClass = "leave-crossing";

/** A link. Its whole address is shown, because a text can say anything about
 * where it leads. */
export function LeaveLink({
  text,
  address,
  onPress,
}: {
  text: ReactNode;
  address: string;
  onPress: () => void;
}) {
  return (
    <button type="button" tabIndex={0} className="leave-link" onClick={onPress}>
      {text}
      {text !== address && <span className="exact"> {address}</span>}
      <Icon of={ArrowUpRight} />
      <span className="unseen">, opens in your browser</span>
    </button>
  );
}
