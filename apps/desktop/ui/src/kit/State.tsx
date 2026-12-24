import type { Problem } from "@sneck/contracts";
import { ArrowLeft, RotateCw, Settings2 } from "lucide-react";
import type { CSSProperties, ReactNode } from "react";
import { explain } from "../core/problem";
import { useSurroundings } from "../core/system";
import { Button } from "./Button";
import { ToneSign } from "./Message";

/** What stands where nothing is. It says what to do next. */
export function EmptyState({
  title,
  picture,
  children,
}: {
  /** Left out where the words below say it all. */
  title?: string | null | undefined;
  picture?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="state">
      {picture && <div className="state-picture">{picture}</div>}
      {title && <h2 className="state-title">{title}</h2>}
      {children && <div className="state-text">{children}</div>}
    </div>
  );
}

/** What failed, whether anything happened or left before it did, and a way on. */
export function FailedState({
  problem,
  onRetry,
  onLeave,
  onAskPermission,
}: {
  problem: Problem;
  /** Left out where nothing can be tried again. */
  onRetry?: (() => void) | undefined;
  /** The way on where nothing can be tried again. */
  onLeave?: (() => void) | undefined;
  onAskPermission?: ((problem: Extract<Problem, { code: "permission-missing" }>) => void) | undefined;
}) {
  const { title, detail, mayRetry } = explain(problem, useSurroundings());
  return (
    <div className="state" role="alert">
      <h2 className="state-title state-failed">
        <ToneSign tone="danger" />
        <span>{title}</span>
      </h2>
      {detail && <p className="state-text">{detail}</p>}
      {mayRetry && !onRetry && onLeave && (
        <p className="state-text">To try it again, go back and open it once more.</p>
      )}
      <div className="state-buttons">
        {problem.code === "permission-missing" && onAskPermission && (
          <Button icon={Settings2} onPress={() => onAskPermission(problem)}>
            Open system settings
          </Button>
        )}
        {mayRetry && onRetry && (
          <Button icon={RotateCw} onPress={onRetry}>
            Try again
          </Button>
        )}
        {!(mayRetry && onRetry) && onLeave && (
          <Button icon={ArrowLeft} onPress={onLeave}>
            Go back
          </Button>
        )}
      </div>
    </div>
  );
}

/** The same in one line, for a page that has something to show all the same. */
export function FailedLine({
  problem,
  onRetry,
  onAskPermission,
}: Parameters<typeof FailedState>[0]) {
  const { title, detail, mayRetry } = explain(problem, useSurroundings());
  return (
    <div className="note message-line" role="alert" data-part>
      <ToneSign tone="danger" />
      <p className="note-words message-words">
        {title}
        {detail && <span className="note-detail">. {detail}</span>}
      </p>
      <div className="message-buttons">
        {problem.code === "permission-missing" && onAskPermission && (
          <Button size="small" icon={Settings2} onPress={() => onAskPermission(problem)}>
            Open system settings
          </Button>
        )}
        {mayRetry && onRetry && (
          <Button size="small" icon={RotateCw} onPress={onRetry}>
            Try again
          </Button>
        )}
      </div>
    </div>
  );
}

/** Gray shapes where content will be, of the size that it will have. */
export function Skeleton({
  shape,
  count = 6,
  columns = 5,
  cell = [1, 1],
}: {
  shape: "rows" | "grid" | "text" | "fields";
  count?: number;
  columns?: number;
  /** Width and height of a cell of a grid. */
  cell?: readonly [number, number];
}) {
  const layout = { "--columns": columns, "--shape": `${cell[0]} / ${cell[1]}` } as CSSProperties;
  return (
    <div className={`skeleton-${shape}`} style={layout} aria-hidden>
      {Array.from({ length: count }, (_, index) => (
        <div key={index} className="skeleton-item">
          {shape === "rows" && <span className="skeleton-icon" />}
          {(shape === "fields" || shape === "grid") && <span className="skeleton-label" />}
          <span className="skeleton-shape" />
        </div>
      ))}
    </div>
  );
}
