import { Check } from "lucide-react";
import { type ReactNode, type Ref, useId } from "react";
import { whenLeaving } from "../core/leaving";
import { Icon } from "./Icon";

/** A box to tick. The words beside it belong to what can be pressed. */
export function Checkbox({
  checked,
  onChange,
  onLeave,
  children,
  disabledBecause,
  describedBy,
  isInvalid = false,
  ref,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  onLeave?: (() => void) | undefined;
  children: ReactNode;
  disabledBecause?: string | undefined;
  describedBy?: string | undefined;
  isInvalid?: boolean;
  ref?: Ref<HTMLInputElement>;
}) {
  const noteId = useId();
  const notes = [describedBy, disabledBecause && noteId].filter(Boolean).join(" ");
  return (
    <div className="checkbox-with-note">
      <label className="checkbox" data-off={disabledBecause !== undefined || undefined}>
        <span className="checkbox-place">
          <input
            ref={ref}
            type="checkbox"
            tabIndex={0}
            className="checkbox-box"
            checked={checked}
            aria-disabled={disabledBecause !== undefined || undefined}
            aria-describedby={notes || undefined}
            aria-invalid={isInvalid || undefined}
            onChange={(event) => {
              if (disabledBecause === undefined) onChange(event.currentTarget.checked);
            }}
            onBlur={() => onLeave && whenLeaving(onLeave)}
          />
          <span className="checkbox-tick">
            <Icon of={Check} />
          </span>
        </span>
        <span className="checkbox-words">{children}</span>
      </label>
      {disabledBecause && (
        <p id={noteId} className="field-info">
          {disabledBecause}
        </p>
      )}
    </div>
  );
}
