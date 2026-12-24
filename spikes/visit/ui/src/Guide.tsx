import {
  Check, CircleDashed, CircleQuestionMark, Copy, Info, type LucideIcon, SkipForward,
  TriangleAlert, X,
} from "lucide-react";
import { type Ref, useEffect, useLayoutEffect, useRef, useState } from "react";

import { app, type Card, on, type Verdict, type View } from "./bridge";

const verdicts: Record<Verdict, { icon: LucideIcon; word: string }> = {
  pass: { icon: Check, word: "Passed" },
  fail: { icon: X, word: "Failed" },
  notProved: { icon: CircleQuestionMark, word: "Not proved" },
  info: { icon: Info, word: "Done" },
  skipped: { icon: SkipForward, word: "Skipped" },
  notRun: { icon: TriangleAlert, word: "Did not run" },
};

const tones = {
  success: { icon: Check, word: "Done" },
  warning: { icon: TriangleAlert, word: "Look here" },
  danger: { icon: X, word: "Measured" },
};

const goesOn = new Set(["start", "again", "next", "openSettings"]);

export function Guide() {
  const [view, setView] = useState<View | null>(null);

  useEffect(() => {
    const events = on("view", setView);
    // Asked once events arrive, so that no card is missed in between.
    void events.listening.then(app.view).then((now) => setView((newer) => newer ?? now));
    return events.stop;
  }, []);

  if (!view) return null;
  return (
    <div className="guide">
      <CardPage key={view.card.title} card={view.card} />
      <nav aria-label="Tests">
        <ul>
          {view.tests.map(({ test, name, verdict, tries }) => {
            const { icon: Icon, word: last } = verdict
              ? verdicts[verdict]
              : { icon: CircleDashed, word: "Open" };
            const word = tries > 1 ? `${last}, try ${tries}` : last;
            return (
              <li key={test}>
                <button
                  type="button"
                  className="test"
                  aria-label={`${name}, ${word}`}
                  aria-current={test === view.current ? "step" : undefined}
                  disabled={!view.open}
                  onClick={() => app.choose(test)}
                >
                  <Icon aria-hidden className={`icon ${verdict ?? "open"}`} />
                  <span className="name">{name}</span>
                  <span className="word">{word}</span>
                </button>
              </li>
            );
          })}
        </ul>
        {!view.open && <p className="aside">You can choose another test when this one is over.</p>}
        <p className="aside">Test build {view.build}</p>
      </nav>
    </div>
  );
}

function CardPage({ card }: { card: Card }) {
  const title = useRef<HTMLHeadingElement>(null);
  const main = useRef<HTMLButtonElement>(null);

  // Enter copies the text if there is one, or goes on. A question and a page
  // that waits have no such button, so that a stray Enter answers and stops
  // nothing. The title gets the focus there, together with the page itself, so that
  // no key press is lost.
  //
  // The last page keeps its title while its buttons go away. If the one that had the
  // focus is gone, the page starts over with it.
  const begin = () => (main.current ?? title.current)?.focus();
  useLayoutEffect(begin, []);
  useLayoutEffect(() => {
    if (document.activeElement === document.body) begin();
  }, [card]);

  const leads = !card.exact && goesOn.has(card.buttons[0]?.press ?? "");
  const Tone = card.note && tones[card.note.tone];
  return (
    <main aria-labelledby="title">
      <div className="content">
        <h1 id="title" ref={title} tabIndex={-1}>
          {card.title}
        </h1>
        {card.note && Tone && (
          <p className={`note ${card.note.tone}`} role="status">
            <Tone.icon aria-hidden className="icon" />
            <span>
              <strong>{Tone.word}.</strong> {card.note.text}
            </span>
          </p>
        )}
        {card.text.map((text) => (
          <p key={text}>{text}</p>
        ))}
        {card.steps.length > 0 && (
          <ol>
            {card.steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ol>
        )}
        {card.exact && <Exact text={card.exact} button={main} />}
        {card.progress && (
          <p className="progress">
            <progress aria-label={card.title} value={card.progress[0]} max={card.progress[1]} />
            {card.progress[0]} of {card.progress[1]}
          </p>
        )}
        {card.changes && (
          <p className="changes">
            <strong>What it changes.</strong> {card.changes}
          </p>
        )}
      </div>
      {card.buttons.length > 0 && (
        <div className="buttons">
          {card.buttons.map(({ press, label }, place) => (
            <button
              key={press}
              ref={place === 0 && leads ? main : undefined}
              type="button"
              className={place === 0 && leads ? "button main" : "button"}
              onClick={() => app.press(press)}
            >
              {label}
            </button>
          ))}
        </div>
      )}
    </main>
  );
}

function Exact({ text, button }: { text: string; button: Ref<HTMLButtonElement> }) {
  const [copied, setCopied] = useState<boolean | null>(null);
  return (
    <div className="exact">
      <pre tabIndex={0} aria-label="Text to copy">
        {text}
      </pre>
      <button
        ref={button}
        type="button"
        className="button main"
        onClick={() => void app.copyExact().then(setCopied, () => setCopied(false))}
      >
        <Copy aria-hidden className="icon" />
        Copy
      </button>
      <span role="status">
        {copied === true && "Copied"}
        {copied === false && "Not copied. Select the text and copy it with the keyboard."}
      </span>
    </div>
  );
}
