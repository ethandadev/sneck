import { CalendarDays, ChevronLeft, ChevronRight } from "lucide-react";
import { type Ref, useEffect, useRef, useState } from "react";
import { useKeys } from "../keys/desk";
import { Button } from "./Button";
import {
  addDays,
  addMonths,
  type Day,
  daysIn,
  dayWords,
  isOutside,
  type Limits,
  monthWords,
  readDate,
  readTyped,
  todayWithin,
  usualTime,
  weekday,
  writeDay,
  writeToday,
} from "./dates";
import { type FieldIds, TextInput } from "./Field";
import { Popup } from "./Popup";

interface Props extends Partial<FieldIds> {
  /** `2026-12-23`, with `T14:00` if there is a time, or empty. */
  value: string;
  withTime: boolean;
  limits?: Limits;
  /** Goes up when what is typed has to go, also if the value stays the same. */
  resets?: number;
  /** Gets only what is a date or empty. */
  onChange: (value: string) => void;
  /** What is typed is no date, or a date again. */
  onProblem?: (problem: string | undefined) => void;
  ref?: Ref<HTMLInputElement>;
}

/** A date to type or to pick from a month. */
export function DateInput({
  value,
  withTime,
  limits = {},
  resets = 0,
  onChange,
  onProblem,
  ref,
  ...ids
}: Props) {
  const known = readDate(value);
  const [dayText, setDayText] = useState(known ? writeDay(known.day) : "");
  const [timeText, setTimeText] = useState(known?.time ?? "");
  const [isOpen, setIsOpen] = useState(false);
  const anchor = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const sent = useRef(value);
  const lastReset = useRef(resets);

  // The owner put another date in.
  useEffect(() => {
    if (value === sent.current && resets === lastReset.current) return;
    sent.current = value;
    lastReset.current = resets;
    const next = readDate(value);
    setDayText(next ? writeDay(next.day) : "");
    setTimeText(next?.time ?? "");
    onProblem?.(undefined);
  }, [value, resets, onProblem]);

  const change = (nextDay: string, nextTime: string) => {
    setDayText(nextDay);
    setTimeText(nextTime);
    const result = readTyped(nextDay, nextTime, withTime, limits);
    onProblem?.(result.problem);
    if (result.value !== undefined && result.value !== sent.current) {
      sent.current = result.value;
      onChange(result.value);
    }
  };
  const close = () => {
    setIsOpen(false);
    button.current?.focus();
  };
  const typed = readDate(dayText)?.day;

  return (
    <div ref={anchor} className="date">
      <div className="date-fields">
        <TextInput
          {...ids}
          ref={ref as Ref<HTMLInputElement>}
          value={dayText}
          hint="YYYY-MM-DD"
          inputMode="numeric"
          onChange={(text) => change(text, timeText)}
        />
        <Button
          ref={button}
          icon={CalendarDays}
          iconOnly
          selected={isOpen}
          offFor={ids["aria-disabled"] && ids["aria-describedby"]}
          onPress={() => (isOpen ? close() : setIsOpen(true))}
        >
          Pick from a month
        </Button>
        {withTime && (
          <TextInput
            value={timeText}
            hint="HH:MM"
            inputMode="numeric"
            aria-label="Time"
            aria-disabled={ids["aria-disabled"]}
            onChange={(text) => change(dayText, text)}
          />
        )}
      </div>
      {typed && <p className="field-info">{dayWords(typed)}</p>}
      {isOpen && (
        <Popup anchor={anchor} onClose={close}>
          <Month
            start={typed ?? todayWithin(limits)}
            chosen={typed}
            limits={limits}
            onClose={close}
            onPick={(day) => {
              change(writeDay(day), timeText || (withTime ? usualTime(day, limits) : ""));
              close();
            }}
          />
        </Popup>
      )}
    </div>
  );
}

const weekdays = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

function Month({
  start,
  chosen,
  limits,
  onPick,
  onClose,
}: {
  start: Day;
  chosen: Day | undefined;
  limits: Limits;
  onPick: (day: Day) => void;
  onClose: () => void;
}) {
  const [active, setActive] = useState(start);
  const current = useRef<HTMLButtonElement>(null);
  useEffect(() => current.current?.focus(), [active]);

  const pick = (day: Day) => {
    if (!isOutside(writeDay(day), limits)) onPick(day);
  };
  useKeys({
    place: "calendar",
    act(intent, press) {
      const steps: Partial<Record<typeof intent, Day>> = {
        left: addDays(active, -1),
        right: addDays(active, 1),
        previous: addDays(active, -7),
        next: addDays(active, 7),
        first: addDays(active, -weekday(active)),
        last: addDays(active, 6 - weekday(active)),
        "previous-month": addMonths(active, -1),
        "next-month": addMonths(active, 1),
      };
      const next = steps[intent];
      if (next) setActive(next);
      else if (intent === "leave") onClose();
      else if (intent === "run" && !press.repeat) pick(active);
      return true;
    },
  });

  const first = { ...active, day: 1 };
  const blanks = weekday(first);
  const now = writeToday();
  return (
    <div className="month" role="dialog" aria-label="Pick a date">
      <div className="month-top">
        <Button
          kind="quiet"
          size="small"
          icon={ChevronLeft}
          iconOnly
          onPress={() => setActive(addMonths(active, -1))}
        >
          Month before
        </Button>
        <h2 className="month-title" aria-live="polite">
          {monthWords(active)}
        </h2>
        <Button
          kind="quiet"
          size="small"
          icon={ChevronRight}
          iconOnly
          onPress={() => setActive(addMonths(active, 1))}
        >
          Month after
        </Button>
      </div>
      <div className="month-days">
        {weekdays.map((name) => (
          <span key={name} className="month-weekday" aria-hidden>
            {name}
          </span>
        ))}
        {Array.from({ length: daysIn(active.year, active.month) }, (_, index) => {
          const day = { ...active, day: index + 1 };
          const text = writeDay(day);
          const isActive = day.day === active.day;
          return (
            <button
              key={text}
              ref={isActive ? current : undefined}
              type="button"
              data-choice
              className="month-day"
              style={index === 0 ? { gridColumnStart: blanks + 1 } : undefined}
              data-active={isActive || undefined}
              data-today={text === now || undefined}
              aria-label={dayWords(day)}
              aria-pressed={chosen !== undefined && writeDay(chosen) === text}
              aria-disabled={isOutside(text, limits) || undefined}
              tabIndex={isActive ? 0 : -1}
              onClick={() => pick(day)}
            >
              {day.day}
            </button>
          );
        })}
      </div>
    </div>
  );
}
