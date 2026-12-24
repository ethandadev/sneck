import { ArrowUpRight } from "lucide-react";
import type { ReactNode } from "react";
import { withCodes } from "./Exact";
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

/** So many letters of an address stay beside its arrow. */
const END = 8;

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
  const isBare = text === address;
  const letters = [...address];
  return (
    <button type="button" tabIndex={0} className="leave-link" onClick={onPress}>
      {!isBare && <>{text} </>}
      <span className={isBare ? undefined : "exact"}>
        {withCodes(letters.slice(0, -END).join(""))}
        {/* The arrow never stands alone on a line. */}
        <span className="leave-end">
          {withCodes(letters.slice(-END).join(""))}
          <Icon of={ArrowUpRight} />
        </span>
      </span>
      <span className="unseen">
        , opens {/^https?:/i.test(address) ? "in your browser" : "another app"}
      </span>
    </button>
  );
}
