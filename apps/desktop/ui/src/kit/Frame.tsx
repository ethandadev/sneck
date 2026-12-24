import { ArrowLeft } from "lucide-react";
import { type MouseEvent, type ReactNode, useLayoutEffect, useRef } from "react";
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
  const body = useRef<HTMLDivElement>(null);
  const last = useRef<HTMLElement>(undefined);
  const isCovered = Boolean(cover);
  const wasCovered = useRef(isCovered);
  useLayoutEffect(() => {
    if (wasCovered.current && !isCovered) {
      // It could have been covered from the start, or what had the keyboard is
      // gone by now.
      const back = last.current?.isConnected ? last.current : whereToType(body.current);
      back?.focus({ preventScroll: true });
    }
    wasCovered.current = isCovered;
  }, [isCovered]);
  return (
    <div className="window">
      <div className="outside" aria-hidden />
      <div
        ref={body}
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

function whereToType(body: HTMLElement | null): HTMLElement | null | undefined {
  return (
    body?.querySelector<HTMLElement>("input, textarea") ??
    body?.querySelector<HTMLElement>("[role='listbox'], [role='region'], form")
  );
}

/** The keyboard stays where the person types, unless a field was pressed. */
function keepFocus(event: MouseEvent): void {
  if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
}

/** The first line of a page, and under it the sentence that says what Enter
 * does. The sentence has room for two lines, so nothing below it moves. */
export function Head({
  onBack,
  children,
  end,
  link,
  sentence,
  more,
}: {
  onBack?: (() => void) | undefined;
  children: ReactNode;
  /** At the end of the first line, such as a filter. */
  end?: ReactNode;
  /** Beside the title, or under it where its address is too long for that. */
  link?: ReactNode;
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
        {link ? (
          <div className="head-linked">
            {children}
            <p className="head-link">{link}</p>
          </div>
        ) : (
          children
        )}
        {end && (
          <div className="head-end" onMouseDown={keepFocus}>
            {end}
          </div>
        )}
      </div>
      <div className="head-sentence">
        <div className="sentence">{sentence}</div>
        {more && (
          <div className="head-more" onMouseDown={keepFocus}>
            {more}
          </div>
        )}
      </div>
    </header>
  );
}
