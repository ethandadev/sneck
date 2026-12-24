import { type Alert, HOLD_MS } from "@sneck/contracts";
import { useId, useState } from "react";
import { Checkbox } from "../kit/Checkbox";
import { Choices } from "../kit/Choices";
import { ScrollText } from "../kit/ScrollText";
import type { ViewModel } from "./model";
import { PictureView } from "./Pictures";
import { effectOf } from "./tools";

/** A question of an action or an extension that has to be answered first. */
export function AlertPage({ model, alert }: { model: ViewModel; alert: Alert }) {
  const [remember, setRemember] = useState(false);
  const id = useId();
  const answer = (yes: boolean) =>
    model.use(alert.on_answer, { kind: "answer", yes, remember: remember && alert.can_remember });
  const { reach } = effectOf(model, alert.on_answer);
  return (
    <div className="question" role="alertdialog" aria-labelledby={`${id}-title`}>
      <ScrollText label="The question">
        {alert.picture && <PictureView large picture={alert.picture} />}
        <h2 id={`${id}-title`} className="head-title">
          {alert.title}
        </h2>
        {alert.text && <p>{alert.text}</p>}
        {alert.can_remember && (
          <Checkbox checked={remember} onChange={setRemember}>
            Do not ask again
          </Checkbox>
        )}
      </ScrollText>
      <Choices
        place="alert"
        label={alert.title}
        busy={model.working.has(alert.on_answer) ? "yes" : undefined}
        // Something dangerous is never one press away.
        startAt={alert.yes_is_danger ? "no" : "yes"}
        choices={[
          {
            id: "yes",
            title: alert.yes_is_danger ? `Hold to ${lower(alert.yes)}` : alert.yes,
            reach,
            ...(alert.yes_is_danger ? { tone: "danger" as const, holdMs: HOLD_MS } : {}),
          },
          { id: "no", title: alert.no, reach: "here", key: "Esc" },
        ]}
        onChoose={(choice) => answer(choice === "yes")}
        onLeave={() => answer(false)}
      />
    </div>
  );
}

/** "Delete all" becomes "delete all", and "OK" stays as it is. */
function lower(words: string): string {
  return /^\p{Lu}\p{Ll}/u.test(words) ? words.charAt(0).toLowerCase() + words.slice(1) : words;
}
