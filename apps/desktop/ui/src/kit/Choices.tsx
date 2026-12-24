import type { Reach } from "@sneck/contracts";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { useKeys } from "../keys/desk";
import { Bar, ReachSign } from "./Bar";
import { useHold } from "./hold";

export interface Choice {
  id: string;
  /** What happens, in words. */
  title: ReactNode;
  /** The key that does the same, such as Esc. */
  key?: string;
  reach: Reach;
  tone?: "danger";
  /** Has to be held this long. A short press does nothing. */
  holdMs?: number | undefined;
  disabledBecause?: string | undefined;
}

interface Props {
  place: "confirm" | "alert" | "card";
  label: string;
  choices: readonly Choice[];
  /** The one that is selected at first. Without it nothing is. */
  startAt?: string | undefined;
  /** The words that say how to choose. */
  describedBy?: string | undefined;
  /** An answer is on its way, so nothing can be chosen. */
  busy?: string | undefined;
  /** Ignores all keys and presses for now. */
  deaf?: boolean;
  onChoose(id: string): void;
  onHold?(held: boolean): void;
  onLeave(): void;
}

/** Rows to choose from. Each one is a button, and the one with the keyboard is
 * the bar. */
export function Choices({
  place,
  label,
  choices,
  startAt,
  describedBy,
  busy,
  deaf = false,
  onChoose,
  onHold,
  onLeave,
}: Props) {
  const [selected, setSelected] = useState(startAt);
  const box = useRef<HTMLDivElement>(null);
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  // A press that began too early never counts, also if it ends in time.
  const pressed = useRef<string>(undefined);
  const hold = useHold((held) => onHold?.(held), onChoose);

  useEffect(() => {
    const target = startAt === undefined ? undefined : buttons.current.get(startAt);
    (target ?? box.current)?.focus();
  }, [startAt]);

  const isOff = (choice: Choice | undefined) =>
    deaf || busy !== undefined || choice === undefined || choice.disabledBecause !== undefined;
  const move = (step: number) => {
    const now = choices.findIndex((choice) => choice.id === selected);
    const next = now === -1 ? (step > 0 ? 0 : choices.length - 1) : now + step;
    const target = choices[Math.min(choices.length - 1, Math.max(0, next))];
    if (target) buttons.current.get(target.id)?.focus();
  };

  useKeys({
    place,
    act(intent, press) {
      if (deaf) return true;
      if (hold.isHeld()) hold.release();
      if (intent === "next") move(1);
      else if (intent === "previous") move(-1);
      else if (intent === "leave") {
        if (!press.repeat) onLeave();
      } else if (intent === "run") {
        const choice = choices.find(({ id }) => id === selected);
        // A key that is still down from before is no press.
        if (press.repeat || !choice || isOff(choice)) return true;
        if (choice.holdMs === undefined) onChoose(choice.id);
        else hold.start("Enter", choice.id, choice.holdMs);
      } else return false;
      return true;
    },
  });

  return (
    <div
      ref={box}
      className="choices"
      data-place={place}
      role="group"
      aria-label={label}
      aria-describedby={describedBy}
      tabIndex={-1}
    >
      {choices.map((choice) => {
        const isSelected = choice.id === selected;
        const off = isOff(choice);
        return (
          <button
            key={choice.id}
            ref={(element) => {
              if (element) buttons.current.set(choice.id, element);
              else buttons.current.delete(choice.id);
            }}
            type="button"
            tabIndex={0}
            data-choice
            data-selected={isSelected || undefined}
            data-tone={choice.tone}
            className="choice"
            aria-disabled={off || undefined}
            aria-busy={busy === choice.id || undefined}
            onFocus={() => {
              if (!deaf) setSelected(choice.id);
            }}
            onPointerDown={(event) => {
              if (deaf || event.button !== 0) return;
              // WebKit gives a pressed button no focus by itself.
              event.currentTarget.focus();
              pressed.current = off ? undefined : choice.id;
              if (!off && choice.holdMs !== undefined) {
                hold.start("pointer", choice.id, choice.holdMs);
              }
            }}
            onPointerUp={() => hold.release()}
            onPointerLeave={() => hold.release()}
            onPointerCancel={() => hold.release()}
            onClick={(event) => {
              // A screen reader presses without a pointer.
              const counts = event.detail === 0 || pressed.current === choice.id;
              pressed.current = undefined;
              if (counts && !off && choice.holdMs === undefined) onChoose(choice.id);
            }}
          >
            {isSelected && !off && <Bar reach={choice.reach} tone={choice.tone ?? "ink"} />}
            {isSelected && choice.holdMs !== undefined && !off && (
              <span className="choice-hold">
                <span ref={hold.fill} className="choice-fill" />
              </span>
            )}
            <span className="choice-content" data-reach={choice.reach}>
              <span className="choice-words">{choice.title}</span>
              <span className="choice-key">
                {busy === choice.id
                  ? "Working"
                  : (choice.disabledBecause ??
                    (isSelected && !off ? enterWords(choice) : choice.key))}
              </span>
            </span>
            {(!isSelected || off) && (
              <span className="row-outside">
                <ReachSign reach={choice.reach} />
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}

/** The words on a bar that is held, from what the button for it would say and
 * what it happens to. "Delete all" becomes "Hold to delete all", and "OK" stays
 * as it is. */
export function holdTo(what: string, target?: string): string {
  const starts = /^\p{Lu}\p{Ll}/u.test(what);
  const words = starts ? what.charAt(0).toLowerCase() + what.slice(1) : what;
  return target === undefined ? `Hold to ${words}` : `Hold to ${words} (${target})`;
}

function enterWords(choice: Choice): string {
  return choice.holdMs === undefined ? "Enter" : "Hold Enter";
}
