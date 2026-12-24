import type { InputSource, ResolvedCall, Target, Value } from "@sneck/contracts";
import { Fragment, type ReactNode } from "react";
import { LeaveArrow } from "../kit/Leave";
import { Notice } from "../kit/Message";
import { exactPieces } from "./exact";

/** A value as it is, with a code for everything hidden in it. Words of the
 * person are `said`, so they stand in quotes and in the font for reading. */
export function Exact({ text, said = false }: { text: string; said?: boolean }) {
  if (text === "") return <span className="exact-empty">empty</span>;
  const value = (
    <bdi className={said ? "exact-value" : "exact exact-value"}>
      {exactPieces(text).map((piece, index) =>
        piece.kind === "text" ? (
          <Fragment key={index}>{piece.text}</Fragment>
        ) : (
          <span key={index} className="exact-code">
            {piece.code}
          </span>
        ),
      )}
    </bdi>
  );
  return said ? <q>{value}</q> : value;
}

function ExactValues({ value }: { value: Value }) {
  if (!Array.isArray(value)) return <Exact text={String(value)} />;
  if (value.length === 0) return <Exact text="" />;
  return (
    <ul>
      {value.map((one, index) => (
        <li key={index}>
          <Exact text={Array.isArray(one) ? JSON.stringify(one) : String(one)} />
        </li>
      ))}
    </ul>
  );
}

const sources: Record<InputSource, string> = {
  typed: "typed",
  selection: "selected text",
  clipboard: "copied text",
  files: "selected files",
  assistant: "written by the assistant",
  earlier: "from what was done before",
  default: "the usual value",
};

export function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="call-fact">
      <dt>{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}

/** Exactly what a call would do, to what, and what would leave. */
export function CallFacts({
  call,
  heading,
}: {
  call: ResolvedCall;
  /** What stands above it already. */
  heading?: string;
}) {
  const inputs = Object.entries(call.input.values);
  // Not everything that has to be held destroys what it names. Restarting an
  // app does not, but it can lose work in it.
  const verb = { read: "Reads", change: "Changes", destroy: "Affects" }[call.risk];
  return (
    <>
      {call.reads.length > 0 && (
        <Fact label="Looks at">
          {call.reads.map((read) => (
            <p key={read.what}>{read.what}</p>
          ))}
        </Fact>
      )}
      {call.does !== heading && (
        <Fact label="Does">
          <p>{call.does}</p>
        </Fact>
      )}
      {call.targets.length > 0 && (
        <Fact label={verb}>
          <ul className="call-targets" aria-label={`${verb} ${countOf(call.targets)}`}>
            {call.targets.map((target) => (
              <TargetRow key={`${target.kind}:${target.id}`} target={target} />
            ))}
          </ul>
        </Fact>
      )}
      {(inputs.length > 0 || call.tool_input != null) && (
        <Fact label="With">
          <ul className="call-inputs">
            {inputs.map(([name, value]) => (
              <li key={name}>
                <span className="call-name">{name}</span>
                <ExactValues value={value ?? ""} />
                <span className="call-source">
                  {sources[call.input.sources[name] ?? "assistant"]}
                </span>
              </li>
            ))}
            {call.tool_input != null && (
              <li>
                <Exact text={JSON.stringify(call.tool_input, null, 2)} />
              </li>
            )}
          </ul>
        </Fact>
      )}
      {call.sends.length > 0 && (
        <Fact label="Sends">
          <ul className="call-inputs">
            {call.sends.map((send) => (
              <li key={send.to} className="call-send">
                <LeaveArrow />
                <span>
                  {send.inputs.length > 0 ? send.inputs.join(", ") : "Nothing you typed"} to{" "}
                  <Exact text={send.to} />. It sees your internet address.
                </span>
              </li>
            ))}
          </ul>
        </Fact>
      )}
      {call.notes.map((note) => (
        <Notice key={note} tone="warning">
          {note}
        </Notice>
      ))}
    </>
  );
}

function TargetRow({ target }: { target: Target }) {
  const more =
    target.shown.length > 0
      ? target.shown
      : Object.entries(target.facts).map(([name, value]) => `${name} ${String(value)}`);
  return (
    <li className="call-target">
      {!target.id.endsWith(target.name) && <Exact text={target.name} />}
      <Exact text={target.id} />
      {more.length > 0 && <span className="call-source">{more.join(", ")}</span>}
    </li>
  );
}

const kinds: { [kind in Target["kind"]]?: string } = {
  app: "apps",
  extension: "extensions",
  link: "links",
  process: "processes",
  window: "windows",
};

/** How many there are, such as "3 apps". */
export function countOf(targets: readonly Target[]): string {
  const [first] = targets;
  const isOneKind = targets.every(({ kind }) => kind === first?.kind);
  const many = (first && isOneKind && kinds[first.kind]) || "items";
  return targets.length === 1 ? "1 item" : `${targets.length.toLocaleString("en-US")} ${many}`;
}

/** The one thing that a call changes or how many there are, for the words on the
 * bar that is held. Nothing if the title of the call has the name already. */
export function affectedBy(call: ResolvedCall, title = ""): string | undefined {
  const [first, ...others] = call.targets;
  if (!first || (others.length === 0 && title.includes(first.name))) return undefined;
  return others.length === 0 ? first.name : countOf(call.targets);
}
