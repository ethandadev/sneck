import type { ApprovalCard, ApprovalChoice } from "@sneck/contracts";
import { type ReactNode, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { clockTime } from "../core/clock";
import { explain } from "../core/problem";
import { useSurroundings } from "../core/system";
import { Choices } from "../kit/Choices";
import { Exact, Told } from "../kit/Exact";
import { Frame } from "../kit/Frame";
import { Notice } from "../kit/Message";
import { ScrollBar } from "../kit/ScrollBar";
import { EmptyState, FailedState, Skeleton } from "../kit/State";
import { type Approval, choicesOf } from "./approval";
import { CallFacts, Fact } from "./Facts";

/** The window in which the person decides about one step of a model. */
export function ApprovalPage({ approval }: { approval: Approval }) {
  useSyncExternalStore(approval.subscribe, approval.version);
  const { card, state, problem } = approval;
  if (state === "unreachable" && problem) {
    return (
      <Frame>
        <FailedState problem={problem} onRetry={() => void approval.start()} />
      </Frame>
    );
  }
  if (!card) {
    return (
      <Frame>
        {state === "starting" ? (
          <Skeleton shape="rows" />
        ) : (
          <EmptyState title="Nothing asks for your approval">
            This window opens when an assistant wants to run something.
          </EmptyState>
        )}
      </Frame>
    );
  }
  return <Card key={approval.shows} card={card} approval={approval} />;
}

function Card({ card, approval }: { card: ApprovalCard; approval: Approval }) {
  const { question } = card;
  const { isOver, isDeaf, answering, problem } = approval;
  const surroundings = useSurroundings();
  const [hasSeenAll, setHasSeenAll] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const end = useRef<HTMLDivElement>(null);

  // Two frames later it is really painted.
  useEffect(() => {
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => approval.shown(card.id));
    });
    const again = () => {
      if (document.visibilityState === "visible") approval.shown(card.id);
    };
    document.addEventListener("visibilitychange", again);
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener("visibilitychange", again);
    };
  }, [approval, card.id]);

  useLayoutEffect(() => {
    if (!end.current) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) setHasSeenAll(true);
      },
      { root: box.current },
    );
    observer.observe(end.current);
    return () => observer.disconnect();
  }, []);

  const explained = problem && explain(problem, surroundings);
  return (
    <Frame>
      <header className="card-head">
        <h1 className="head-title">
          <Told text={`${question.model} asks to run step ${question.step}: ${question.title}`} />
        </h1>
        <p className="card-number">
          Request <span className="exact">{card.number}</span>
        </p>
      </header>
      <div className="scroll">
        <main
          ref={box}
          className="card-facts"
          // Scrolling it needs a key, and the rows below use the arrows.
          tabIndex={0}
          aria-label="What it wants to do"
        >
          <dl>
            <Fact label="You asked">
              <Exact text={question.asked} said />
            </Fact>
            {question.earlier.length > 0 && (
              <Fact label="Done">
                <ol className="card-steps">
                  {question.earlier.map((step, index) => (
                    <li key={index}>
                      <span>
                        {index + 1}. <Told text={step.title} />
                      </span>
                      {step.left_at != null && <LeftAt at={step.left_at} />}
                    </li>
                  ))}
                </ol>
              </Fact>
            )}
            <CallFacts call={card.call} />
            <Fact label="Then">
              {question.result_goes_to == null ? (
                <p>The result stays on this computer.</p>
              ) : (
                <p>
                  {question.model} gets the result only if you send it. It then leaves this computer
                  and goes to <Exact text={question.result_goes_to} />.
                </p>
              )}
            </Fact>
          </dl>
          <div ref={end} className="card-end" />
        </main>
        <ScrollBar of={box} />
      </div>
      <div className="card-answer" role="status">
        {explained && (
          <Notice tone={isOver ? "danger" : "warning"}>
            {explained.title}
            {isOver && explained.detail ? `. ${explained.detail}` : ""}
          </Notice>
        )}
        {approval.isTaken && <Notice tone="plain">Your answer was sent.</Notice>}
        {isOver && !explained && (
          <Notice tone="plain">This request is over. Nothing was run.</Notice>
        )}
      </div>
      {!isOver && (
        <Choices
          place="card"
          label="Your answer"
          describedBy="card-how"
          choices={choicesOf(card, hasSeenAll).map((choice) => ({
            ...choice,
            title: <Told text={choice.title} />,
          }))}
          busy={answering}
          deaf={isDeaf}
          onChoose={(choice) => void approval.answer(choice as ApprovalChoice)}
          onHold={(held) => approval.hold(held)}
          onLeave={() => void approval.answer("stop")}
        />
      )}
      {isOver || approval.isTaken || explained ? (
        <div className="foot" />
      ) : (
        <p id="card-how" className="card-how">
          Press Down to pick, then Enter.
        </p>
      )}
    </Frame>
  );
}

/** When something of a step left the computer, on that side of the line. */
function LeftAt({ at }: { at: number }): ReactNode {
  const time = clockTime(at);
  return (
    <time
      className="card-time"
      dateTime={new Date(at).toISOString()}
      title={`Left this computer at ${time}`}
    >
      <span className="unseen">Left this computer at </span>
      {time}
    </time>
  );
}
