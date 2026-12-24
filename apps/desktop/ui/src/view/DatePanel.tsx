import { useLayoutEffect, useRef, useState } from "react";
import { useKeys } from "../keys/desk";
import { moveWithin } from "../keys/parts";
import { Button } from "../kit/Button";
import { DateInput } from "../kit/DateInput";
import { limitWords } from "../kit/dates";
import { Field } from "../kit/Field";
import { LeaveArrow } from "../kit/Leave";
import { firstControl } from "./Fields";
import { effectOf, useView } from "./tools";
import type { NodeOf } from "./tree";

type DateAction = NodeOf<"panel-action"> & {
  picks_date: NonNullable<NodeOf<"panel-action">["picks_date"]>;
};

export function asksForDate(action: NodeOf<"panel-action">): action is DateAction {
  return action.picks_date != null;
}

/** Asks for the date that an action needs, in the place of the panel. */
export function DatePanel({
  action,
  onRun,
  onClose,
}: {
  action: DateAction;
  /** Gets an empty text for no date. */
  onRun: (date: string) => void;
  onClose: () => void;
}) {
  const { model } = useView();
  const { with_time: withTime, ...limits } = action.picks_date;
  const [date, setDate] = useState("");
  const [problem, setProblem] = useState<string>();
  const [isTold, setIsTold] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    // The panel of actions has already given the keyboard back by now.
    const before = document.activeElement;
    firstControl(box.current)?.focus();
    return () => {
      if (before instanceof HTMLElement) before.focus({ preventScroll: true });
    };
  }, []);

  const run = () => {
    if (problem === undefined) {
      onRun(date);
      return;
    }
    setIsTold(true);
    firstControl(box.current)?.focus();
  };
  useKeys({
    place: "date",
    act(intent, press) {
      if (intent === "next-part") moveWithin(box.current, 1);
      else if (intent === "previous-part") moveWithin(box.current, -1);
      else if (press.repeat) return true;
      else if (intent === "leave") onClose();
      else run();
      return true;
    },
  });

  const { does, reach } = effectOf(model, action.on_run);
  const known = limitWords(limits, withTime);
  const free = "Leave it empty to go on without a date.";
  const error = isTold ? problem : undefined;
  return (
    <div ref={box} className="panel panel-date" role="dialog" aria-modal aria-label={action.title}>
      <h2 className="small-title">{action.title}</h2>
      <Field
        label={withTime ? "Date and time" : "Date"}
        // The mistake can be the limits already, and once is enough.
        info={known && known !== error ? `${known}. ${free}` : free}
        error={error}
      >
        {(ids) => (
          <DateInput
            {...ids}
            value={date}
            withTime={withTime}
            limits={limits}
            onChange={setDate}
            onProblem={setProblem}
          />
        )}
      </Field>
      <p className="panel-date-does">
        {reach === "outside" && <LeaveArrow />}
        <span>{does}</span>
      </p>
      <div className="message-buttons">
        <Button onPress={onClose}>Go back</Button>
        <Button kind={action.style === "danger" ? "danger" : "main"} onPress={run}>
          {action.title}
        </Button>
      </div>
    </div>
  );
}
