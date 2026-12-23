import { ArrowLeft } from "lucide-react";
import type { ReactNode } from "react";
import { Line } from "./Bar";
import { Button } from "./Button";

/** The window with its line. What covers it takes the keyboard away from the
 * rest, which stays where it is. */
export function Frame({
  dashed = false,
  cover,
  children,
}: {
  dashed?: boolean;
  cover?: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className="window">
      <div className="window-body" inert={cover ? true : undefined}>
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
