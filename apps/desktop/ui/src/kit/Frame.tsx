import { ArrowLeft } from "lucide-react";
import { type ReactNode, useLayoutEffect, useRef } from "react";
import { Line } from "./Bar";
import { Button } from "./Button";

/** The window with its line. What covers it takes the keyboard away from the
 * rest and gives it back in the end. */
export function Frame({
  dashed = false,
  cover,
  children,
}: {
  dashed?: boolean;
  cover?: ReactNode;
  children: ReactNode;
}) {
  const last = useRef<HTMLElement>(undefined);
  const isCovered = Boolean(cover);
  useLayoutEffect(() => {
    if (!isCovered) last.current?.focus({ preventScroll: true });
  }, [isCovered]);
  return (
    <div className="window">
      <div className="outside" aria-hidden />
      <div
        className="window-body"
        inert={isCovered || undefined}
        onFocus={(event) => {
          last.current = event.target;
        }}
      >
        {children}
      </div>
      {cover && <div className="window-cover">{cover}</div>}
      <Line dashed={dashed} />
    </div>
  );
}

/** The first line of a page, and under it the sentence that says what Enter
 * does. The sentence has room for two lines, so nothing below it moves. */
export function Head({
  onBack,
  children,
  end,
  sentence,
  more,
}: {
  onBack?: (() => void) | undefined;
  children: ReactNode;
  /** At the end of the first line, such as a filter. */
  end?: ReactNode;
  sentence: ReactNode;
  /** At the end of the sentence. */
  more?: ReactNode;
}) {
  return (
    <header className="head" data-part>
      <div className="head-line">
        {onBack && (
          <Button kind="quiet" icon={ArrowLeft} iconOnly onPress={onBack}>
            Back, Esc
          </Button>
        )}
        {children}
        {end && <div className="head-end">{end}</div>}
      </div>
      <div className="head-sentence">
        <div className="sentence">{sentence}</div>
        {more}
      </div>
    </header>
  );
}
