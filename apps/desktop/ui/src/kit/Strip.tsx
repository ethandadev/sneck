import { Undo2, X } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { Button } from "./Button";

/** How long an offer to undo stays, not counting the time it is held. */
export const OFFER_MS = 8000;

/** Counts down only while nobody points at it or has the keyboard in it. */
export function useCountdown(key: unknown, onEnd: () => void) {
  const [isHeld, setIsHeld] = useState(false);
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
    isHeld,
    hold: {
      onPointerEnter: () => setIsHeld(true),
      onPointerLeave: () => setIsHeld(false),
      onFocus: () => setIsHeld(true),
      onBlur: () => setIsHeld(false),
    },
  };
}

/** What was done, with a way back while there is one. */
export function UndoStrip({
  text,
  onUndo,
  undoing = false,
  error,
  onClose,
  onEnd,
}: {
  text: ReactNode;
  /** Left out where nothing can be undone. */
  onUndo?: (() => void) | undefined;
  undoing?: boolean;
  error?: string | undefined;
  onClose?: (() => void) | undefined;
  onEnd: () => void;
}) {
  const { hold } = useCountdown(text, onEnd);
  return (
    <div className="strip" {...hold}>
      <span className="strip-text" role="status">
        {error ?? text}
      </span>
      {onUndo && (
        <Button kind="quiet" size="small" icon={Undo2} loading={undoing} onPress={onUndo}>
          {error === undefined ? "Undo" : "Try again"}
        </Button>
      )}
      {onClose && (
        <Button kind="quiet" size="small" icon={X} iconOnly onPress={onClose}>
          Close this message
        </Button>
      )}
    </div>
  );
}
