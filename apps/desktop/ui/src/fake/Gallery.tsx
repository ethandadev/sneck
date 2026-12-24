import { Copy, Trash2 } from "lucide-react";
import { type ReactNode, useState } from "react";
import { KeyDesk } from "../keys/desk";
import { Button, type ButtonProps } from "../kit/Button";
import { Checkbox } from "../kit/Checkbox";
import { DateInput } from "../kit/DateInput";
import { Field, type FieldIds, TextArea, TextInput } from "../kit/Field";
import { LeaveLink } from "../kit/Leave";
import { Notice } from "../kit/Message";
import { Select } from "../kit/Select";
import { EmptyState, FailedState, Skeleton } from "../kit/State";

const nothing = () => {};
const why = "Pick a file first";
// The browser tests force these three, because no property can.
const forced = ["hover", "focus-visible", "active"] as const;
const options = ["Front door", "Hall", "Kitchen"].map((title) => ({ value: title, title }));

/** Every control in every state, for looking at them side by side. */
export function Gallery() {
  return (
    <KeyDesk>
      <main className="samples">
        <h1>Controls in every state</h1>
        <p>Nothing here does anything. All of it is sample data.</p>
        {(["main", "plain", "quiet", "danger"] as const).map((kind) => (
          <Row key={kind} name={`Button, ${kind}`}>
            <ButtonStates kind={kind} />
          </Row>
        ))}
        <Row name="Button, icon only">
          <ButtonStates kind="plain" icon={Copy} iconOnly />
        </Row>
        <Row name="Button, small and large">
          <State name="small">
            <Button size="small" icon={Trash2} onPress={nothing}>
              Take it away
            </Button>
          </State>
          <State name="large">
            <Button size="large" onPress={nothing}>
              Take it away
            </Button>
          </State>
          <State name="link that leaves">
            <LeaveLink
              text="The sample guide"
              address="https://guide.example/latches"
              onPress={nothing}
            />
          </State>
        </Row>
        <Row name="Text field">
          <FieldStates
            control={(ids, state) => (
              <Typed ids={ids} start={state === "empty" ? "" : "Front door"} />
            )}
          />
        </Row>
        <Row name="Several lines">
          <FieldStates
            control={(ids, state) => <Lines ids={ids} isEmpty={state === "empty"} />}
          />
        </Row>
        <Row name="Select">
          <FieldStates
            control={(ids, state) => (
              <Select
                {...ids}
                options={options}
                value={state === "empty" ? [] : ["Hall"]}
                onChoose={nothing}
              />
            )}
          />
        </Row>
        <Row name="Date">
          <FieldStates
            control={(ids, state) => <Day ids={ids} start={state === "empty" ? "" : "2026-12-21"} />}
          />
        </Row>
        <Row name="Checkbox">
          <CheckboxStates />
        </Row>
        <Row name="Messages">
          {(["plain", "success", "warning", "danger"] as const).map((tone) => (
            <State key={tone} name={tone}>
              <Notice tone={tone}>Something happened here</Notice>
            </State>
          ))}
        </Row>
        <Row name="Empty, failed and loading">
          <State name="empty">
            <EmptyState title="No tickets">Report something first.</EmptyState>
          </State>
          <State name="failed">
            <FailedState
              problem={{ code: "network", host: "tickets.example", message: "tickets.example did not answer", sent: true }}
              onRetry={nothing}
            />
          </State>
          <State name="loading">
            <Skeleton shape="fields" count={2} />
          </State>
        </Row>
      </main>
    </KeyDesk>
  );
}

function Row({ name, children }: { name: string; children: ReactNode }) {
  return (
    <section className="gallery-row">
      <h2>{name}</h2>
      <div className="gallery-states">{children}</div>
    </section>
  );
}

function State({
  name,
  force,
  children,
}: {
  name: string;
  force?: (typeof forced)[number] | undefined;
  children: ReactNode;
}) {
  return (
    <div className="gallery-state" data-force={force}>
      <p className="quiet">{name}</p>
      {children}
    </div>
  );
}

function ButtonStates(more: Pick<ButtonProps, "kind" | "icon" | "iconOnly">) {
  const button = (props: Partial<ButtonProps> = {}) => (
    <Button {...more} {...props} onPress={nothing}>
      Copy it
    </Button>
  );
  return (
    <>
      <State name="default">{button()}</State>
      {forced.map((state) => (
        <State key={state} name={state} force={state}>
          {button()}
        </State>
      ))}
      <State name="disabled">{button({ disabledBecause: why })}</State>
      <State name="loading">{button({ loading: true })}</State>
      <State name="selected">{button({ selected: true })}</State>
      <State name="error">{button({ error: "It was not copied" })}</State>
    </>
  );
}

function FieldStates({ control }: { control: (ids: FieldIds, state: string) => ReactNode }) {
  const states = ["default", "empty", ...forced, "disabled", "loading", "error"] as const;
  return states.map((state) => (
    <State key={state} name={state} force={forced.find((one) => one === state)}>
      <Field
        label="Place"
        info={state === "default" ? "Where it is broken" : undefined}
        error={state === "error" ? "Type a place first" : undefined}
        leaves={state === "default"}
        loading={state === "loading"}
        disabledBecause={state === "disabled" ? why : undefined}
      >
        {(ids) => control(ids, state)}
      </Field>
    </State>
  ));
}

function Typed({ ids, start }: { ids: FieldIds; start: string }) {
  const [text, setText] = useState(start);
  return <TextInput {...ids} value={text} onChange={setText} hint="In a few words" />;
}

function Lines({ ids, isEmpty }: { ids: FieldIds; isEmpty: boolean }) {
  const [text, setText] = useState(
    isEmpty ? "" : "The door does not close.\nIt started on Monday.",
  );
  return <TextArea {...ids} value={text} onChange={setText} hint="What happened" />;
}

function Day({ ids, start }: { ids: FieldIds; start: string }) {
  const [day, setDay] = useState(start);
  return <DateInput {...ids} value={day} withTime onChange={setDay} onProblem={nothing} />;
}

function CheckboxStates() {
  const [checked, setChecked] = useState(false);
  const box = (props: Partial<Parameters<typeof Checkbox>[0]> = {}) => (
    <Checkbox checked={checked} onChange={setChecked} {...props}>
      Remember this
    </Checkbox>
  );
  return (
    <>
      <State name="default">{box()}</State>
      {forced.map((state) => (
        <State key={state} name={state} force={state}>
          {box()}
        </State>
      ))}
      <State name="disabled">{box({ disabledBecause: why })}</State>
      <State name="selected">{box({ checked: true })}</State>
      <State name="error">
        <Field error="Your choice was not saved. The disk is full.">
          {(ids) => box({ isInvalid: true, describedBy: ids["aria-describedby"] })}
        </Field>
      </State>
    </>
  );
}
