import type { Reach, TextRange } from "@sneck/contracts";
import { Fragment, type ReactNode } from "react";
import { ReachSign } from "./Bar";

export interface Hints {
  row?: string | null | undefined;
  picture?: string | null | undefined;
  title?: string | null | undefined;
  subtitle?: string | null | undefined;
}

interface Props {
  picture?: ReactNode;
  title: string;
  /** Shown when the pointer rests on the row or on one part of it. */
  hints?: Hints | undefined;
  /** The letters of the title that matched. */
  matches?: readonly TextRange[];
  subtitle?: string | null | undefined;
  /** At the end of the row, before the words for Enter. */
  end?: ReactNode;
  /** What Enter does here, such as "Open". */
  enter?: string | undefined;
  /** Takes the place of `enter` for a row that has nothing to run. */
  number?: number | undefined;
  reach: Reach;
  selected: boolean;
  /** Shows on the other side of the line where an unselected row leads. */
  sign?: boolean;
  /** Something the row started has not answered yet. */
  working?: boolean;
  tone?: "danger" | undefined;
}

/** What stands in a row. Nothing in it moves when the row is selected. */
export function RowContent({
  picture,
  title,
  hints = {},
  matches = [],
  subtitle,
  end,
  enter,
  number,
  reach,
  selected,
  sign = true,
  working = false,
  tone,
}: Props) {
  return (
    <span
      className="row-content"
      data-reach={reach}
      data-selected={selected || undefined}
      data-tone={tone}
      title={hints.row ?? undefined}
    >
      <span className="row-main">
        {picture !== undefined && (
          <span className="row-picture" title={hints.picture ?? undefined}>
            {picture}
          </span>
        )}
        <span className="row-title" title={hints.title ?? undefined}>
          {marked(title, matches)}
        </span>
        {subtitle && (
          <span className="row-subtitle" title={hints.subtitle ?? undefined}>
            {subtitle}
          </span>
        )}
        <span className="row-space" />
        {end}
        {enter !== undefined && (
          <span className="row-enter" data-hidden={!selected || undefined}>
            <span className="row-enter-words">{enter}</span>
            {working ? ", working" : ", Enter"}
          </span>
        )}
      </span>
      {number !== undefined && <span className="row-number">{number}</span>}
      {sign && !selected && (
        <span className="row-outside">
          <ReachSign reach={reach} />
        </span>
      )}
    </span>
  );
}

function marked(text: string, ranges: readonly TextRange[]): ReactNode {
  if (ranges.length === 0) return text;
  const parts: ReactNode[] = [];
  let done = 0;
  for (const { start, end } of ranges) {
    if (start < done || end > text.length) continue;
    parts.push(
      <Fragment key={start}>
        {text.slice(done, start)}
        <b className="row-match">{text.slice(start, end)}</b>
      </Fragment>,
    );
    done = end;
  }
  return [...parts, text.slice(done)];
}
