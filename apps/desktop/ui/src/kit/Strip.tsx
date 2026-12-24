import { RotateCw, Undo2, X } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Button } from "./Button";

/** How long an offer to undo stays, not counting the time it is held. */
export const OFFER_MS = 8000;

/** What to say after an undo that brings no words of its own. */
export const UNDONE = "It is as it was before";

/** Counts down only while nobody points at it or has the keyboard in it, and
 * while nothing is `busy` that it still has to tell about. */
export function useCountdown(key: unknown, onEnd: () => void, busy = false) {
  const [isPointedAt, setIsPointedAt] = useState(false);
  const [hasFocus, setHasFocus] = useState(false);
  const isHeld = isPointedAt || hasFocus || busy;
  const left = useRef(OFFER_MS);
  const end = useRef(onEnd);
  useEffect(() => {
    end.current = onEnd;
  });
  useEffect(() => {
    left.current = OFFER_MS;
  }, [key]);
  useEffect(() => {
    if (isHeld) return;
    const since = performance.now();
    const timer = setTimeout(() => end.current(), left.current);
    return () => {
      clearTimeout(timer);
      left.current -= performance.now() - since;
    };
  }, [isHeld, key]);
  return {
    onPointerEnter: () => setIsPointedAt(true),
    onPointerLeave: () => setIsPointedAt(false),
    onFocus: () => setHasFocus(true),
    onBlur: () => setHasFocus(false),
  };
}

/** What was done, with a way back while there is one, or with what else can be
 * done now. */
export function UndoStrip({
  text,
  onUndo,
  undoing = false,
  error,
  buttons = [],
  onClose,
  onEnd,
}: {
  text: ReactNode;
  /** Left out where nothing can be undone. */
  onUndo?: (() => void) | undefined;
  undoing?: boolean | undefined;
  error?: string | undefined;
  buttons?: { title: string; onPress: () => void }[] | undefined;
  onClose?: (() => void) | undefined;
  onEnd: () => void;
}) {
  // A failure is new to the person, so it gets the whole time as well.
  const hold = useCountdown(error ?? text, onEnd, undoing);
  return (
    <div className="strip" {...hold}>
      <span className="strip-text" role="status">
        {error ?? text}
      </span>
      {onUndo && (
        <Button
          kind="quiet"
          size="small"
          icon={error === undefined ? Undo2 : RotateCw}
          loading={undoing}
          onPress={onUndo}
        >
          {error === undefined ? "Undo" : "Try again"}
        </Button>
      )}
      {buttons.map(({ title, onPress }, index) => (
        <Button key={index} size="small" onPress={onPress}>
          {title}
        </Button>
      ))}
      {onClose && (
        <Button kind="quiet" size="small" icon={X} iconOnly onPress={onClose}>
          Close this message
        </Button>
      )}
    </div>
  );
}
