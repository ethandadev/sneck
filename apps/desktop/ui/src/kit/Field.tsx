import { CircleAlert, Eye, EyeOff } from "lucide-react";
import {
  type InputHTMLAttributes,
  type ReactNode,
  type Ref,
  type TextareaHTMLAttributes,
  useId,
  useState,
} from "react";
import { Button } from "./Button";
import { Icon } from "./Icon";
import { LeaveArrow } from "./Leave";

/** What ties the parts of a field together for a screen reader. */
export interface FieldIds {
  id: string;
  "aria-describedby": string | undefined;
  "aria-invalid": true | undefined;
  "aria-labelledby": string | undefined;
}

/** A label, a control and what there is to say about both. */
export function Field({
  label,
  info,
  error,
  leaves = false,
  children,
}: {
  label?: string | null | undefined;
  info?: string | null | undefined;
  error?: string | null | undefined;
  /** What is in it leaves the computer when the view runs. */
  leaves?: boolean;
  children: (ids: FieldIds) => ReactNode;
}) {
  const id = useId();
  const notes = [info && `${id}-info`, error && `${id}-error`, leaves && `${id}-leaves`];
  return (
    <div className="field">
      {(label || leaves) && (
        <div className="field-top">
          {label && (
            <label id={`${id}-label`} htmlFor={id} className="field-label">
              {label}
            </label>
          )}
          {leaves && (
            <span id={`${id}-leaves`} className="field-leaves">
              <LeaveArrow />
              <span data-leaves={label ?? undefined}>Leaves this computer</span>
            </span>
          )}
        </div>
      )}
      {children({
        id,
        "aria-describedby": notes.filter(Boolean).join(" ") || undefined,
        "aria-invalid": error ? true : undefined,
        "aria-labelledby": label ? `${id}-label` : undefined,
      })}
      {error && (
        <p id={`${id}-error`} className="field-error">
          <Icon of={CircleAlert} />
          <span>{error}</span>
        </p>
      )}
      {info && (
        <p id={`${id}-info`} className="field-info">
          {info}
        </p>
      )}
    </div>
  );
}

interface TextProps {
  value: string;
  onChange: (value: string) => void;
  onLeave?: (() => void) | undefined;
  /** An example or a hint in the empty field. */
  hint?: string | undefined;
  secret?: boolean;
  exact?: boolean;
  disabled?: boolean;
  loading?: boolean;
  ref?: Ref<HTMLInputElement>;
}

type InputProps = Omit<InputHTMLAttributes<HTMLInputElement>, "onChange" | "value">;

/** One line of text. */
export function TextInput({
  value,
  onChange,
  onLeave,
  hint,
  secret = false,
  exact = false,
  disabled = false,
  loading = false,
  ref,
  ...rest
}: TextProps & InputProps) {
  const [isShown, setIsShown] = useState(false);
  const input = (
    <input
      {...rest}
      ref={ref}
      className={exact ? "input exact" : "input"}
      type={secret && !isShown ? "password" : "text"}
      value={value}
      placeholder={hint}
      disabled={disabled}
      aria-busy={loading || undefined}
      autoComplete="off"
      autoCapitalize="off"
      autoCorrect="off"
      spellCheck={false}
      onChange={(event) => onChange(event.currentTarget.value)}
      onBlur={onLeave}
    />
  );
  if (!secret) return input;
  return (
    <div className="input-with-button">
      {input}
      <Button
        kind="quiet"
        icon={isShown ? EyeOff : Eye}
        iconOnly
        selected={isShown}
        onPress={() => setIsShown(!isShown)}
      >
        Show what you typed
      </Button>
    </div>
  );
}

type AreaProps = Omit<TextareaHTMLAttributes<HTMLTextAreaElement>, "onChange" | "value">;

/** Several lines of text. It grows with them and scrolls after eight. */
export function TextArea({
  value,
  onChange,
  onLeave,
  hint,
  exact = false,
  ref,
  ...rest
}: Omit<TextProps, "ref" | "secret"> & AreaProps & { ref?: Ref<HTMLTextAreaElement> }) {
  return (
    <textarea
      {...rest}
      ref={ref}
      className={exact ? "input input-lines exact" : "input input-lines"}
      value={value}
      placeholder={hint}
      rows={3}
      autoComplete="off"
      autoCapitalize="off"
      spellCheck={false}
      onChange={(event) => onChange(event.currentTarget.value)}
      onBlur={onLeave}
    />
  );
}
