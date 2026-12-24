import type { KeyCombo } from "@sneck/contracts";
import { CircleAlert, LoaderCircle, type LucideIcon } from "lucide-react";
import { type ReactNode, type Ref, useId } from "react";
import { Icon } from "./Icon";
import { Keys } from "./Keys";

export interface ButtonProps {
  /** What happens when it is pressed. */
  children: ReactNode;
  /** `main` is what Enter does, so a view has one of them at most. */
  kind?: "main" | "plain" | "quiet" | "danger";
  size?: "small" | "medium" | "large";
  icon?: LucideIcon;
  /** Shows only the icon. The words stay its name. */
  iconOnly?: boolean;
  keys?: KeyCombo | undefined;
  /** For something that is on or off, or picked out of several. */
  selected?: boolean;
  /** Something it started is still going on. It keeps its width. */
  loading?: boolean;
  /** Why it cannot be pressed now. */
  disabledBecause?: string | undefined;
  /** The same, if the reason already stands somewhere else: the id of it. */
  offFor?: string | undefined;
  /** What went wrong the last time. */
  error?: string | undefined;
  onPress: () => void;
  ref?: Ref<HTMLButtonElement>;
}

export function Button({
  children,
  kind = "plain",
  size = "medium",
  icon,
  iconOnly = false,
  keys,
  selected,
  loading = false,
  disabledBecause,
  offFor,
  error,
  onPress,
  ref,
}: ButtonProps) {
  const noteId = useId();
  const off = loading || disabledBecause !== undefined || offFor !== undefined;
  const note = error ?? disabledBecause;
  const button = (
    <button
      ref={ref}
      type="button"
      // Without it, WebKit skips buttons with Tab, and a press gives no focus.
      tabIndex={0}
      className="button"
      data-kind={kind}
      data-size={size}
      data-icon-only={iconOnly || undefined}
      data-loading={loading || undefined}
      data-failed={error !== undefined || undefined}
      // Still reachable with the keyboard, so that the reason can be found.
      aria-disabled={off || undefined}
      aria-busy={loading || undefined}
      aria-pressed={selected}
      aria-describedby={note ? noteId : offFor}
      title={iconOnly && typeof children === "string" ? children : undefined}
      onClick={() => {
        if (!off) onPress();
      }}
    >
      {loading && (
        <span className="button-wait">
          <Icon of={LoaderCircle} spins />
        </span>
      )}
      <span className="button-face">
        {icon && <Icon of={icon} />}
        <span className={iconOnly ? "unseen" : "button-words"}>{children}</span>
        {keys && <Keys combo={keys} />}
      </span>
    </button>
  );
  if (!note) return button;
  return (
    <span className="button-with-note">
      {button}
      <span id={noteId} className="button-note" data-failed={error !== undefined || undefined}>
        {error !== undefined && <Icon of={CircleAlert} />}
        <span>{note}</span>
      </span>
    </span>
  );
}
