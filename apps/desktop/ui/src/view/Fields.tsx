import type { Value } from "@sneck/contracts";
import { Bold, FileText, Folder, Italic, Link, List, Plus, X } from "lucide-react";
import { type FocusEvent, type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import { whenLeaving } from "../core/leaving";
import { useSurroundings } from "../core/system";
import { Button } from "../kit/Button";
import { Checkbox } from "../kit/Checkbox";
import { DateInput } from "../kit/DateInput";
import { Field, type FieldIds, hasLeft, TextArea, TextInput } from "../kit/Field";
import { Icon } from "../kit/Icon";
import { type Option, Select } from "../kit/Select";
import { optionsOf } from "./model";
import { PictureView } from "./Pictures";
import { useView } from "./tools";
import type { FieldNode, NodeOf } from "./tree";

/** The value of a field and what to do with a new one. */
function useField(node: FieldNode) {
  const { model, root } = useView();
  return {
    value: model.field(root, node),
    error: model.fieldProblem(root, node) ?? node.error,
    resets: model.resetsOf(root, node),
    set: (value: Value) => model.setField(root, node, value),
    setProblem: (problem: string | undefined) => model.setFieldProblem(root, node, problem),
    showProblem: () => model.showFieldProblem(root, node),
  };
}

/** Tells the view when the keyboard comes into a field and when it goes. The menu
 * of a field lies elsewhere in the page and still belongs to it, and React
 * passes its events on to here. */
function useKeyboardIn(node: FieldNode) {
  const { model, root } = useView();
  const isIn = useRef(false);
  return {
    onFocus: () => {
      if (isIn.current) return;
      isIn.current = true;
      // A press leaves the field before only when it is over.
      whenLeaving(() => model.enterField(root, node));
    },
    onBlur: ({ currentTarget, relatedTarget }: FocusEvent<HTMLElement>) => {
      const belongs = (place: EventTarget | null) =>
        place instanceof Element &&
        (currentTarget.contains(place) || place.closest(".popup") !== null);
      if (belongs(relatedTarget) || belongs(document.activeElement)) return;
      isIn.current = false;
      whenLeaving(() => model.leaveField(root, node));
    },
  };
}

/** Where to type or choose first. The buttons around a field only help, and one
 * of them could take something away. */
export function firstControl(box: HTMLElement | null): HTMLElement | null | undefined {
  return box?.querySelector<HTMLElement>("input, textarea, [role='combobox']");
}

/** Moves the keyboard here whenever the owner asks for it. */
function useAskedFocus(node: FieldNode, box: RefObject<HTMLElement | null>): void {
  const { model } = useView();
  const asked = model.focus?.id === node.id ? model.focus.count : 0;
  useEffect(() => {
    if (asked === 0) return;
    const control = firstControl(box.current) ?? box.current?.querySelector<HTMLElement>("button");
    control?.focus();
  }, [asked, box]);
}

/** One field of a form with its label. */
export function FormField({ node, leaves }: { node: FieldNode; leaves: boolean }) {
  const { error, value, set, setProblem } = useField(node);
  const box = useRef<HTMLDivElement>(null);
  const keyboard = useKeyboardIn(node);
  useAskedFocus(node, box);
  // What was wrong is gone with the field, and it must not keep the form back.
  const forget = useRef(setProblem);
  useEffect(() => () => forget.current(undefined), []);
  if (node.kind === "checkbox") {
    return (
      <div ref={box} className="field-frame" {...keyboard}>
        <Field label={undefined} info={node.info} error={error} leaves={leaves}>
          {(ids) => (
            <>
              {node.label && <span className="field-label">{node.label}</span>}
              <Checkbox
                checked={value === true}
                onChange={set}
                describedBy={ids["aria-describedby"]}
                isInvalid={ids["aria-invalid"] === true}
              >
                {node.text}
              </Checkbox>
            </>
          )}
        </Field>
      </div>
    );
  }
  return (
    <div ref={box} className="field-frame" {...keyboard}>
      <Field label={node.label} info={node.info} error={error} leaves={leaves}>
        {(ids) => <Control node={node} ids={ids} />}
      </Field>
    </div>
  );
}

function Control({ node, ids }: { node: Exclude<FieldNode, NodeOf<"checkbox">>; ids: FieldIds }) {
  const { value, set, setProblem, resets } = useField(node);
  switch (node.kind) {
    case "text-field":
      return <TextControl node={node} ids={ids} />;
    case "date-field":
      return (
        <DateInput
          {...ids}
          value={String(value)}
          withTime={node.with_time}
          earliest={node.earliest ?? undefined}
          latest={node.latest ?? undefined}
          resets={resets}
          onChange={set}
          onProblem={setProblem}
        />
      );
    case "dropdown":
      return <DropdownControl node={node} ids={ids} />;
    case "tag-picker":
      return <TagControl node={node} ids={ids} />;
    case "file-picker":
      return <FileControl node={node} ids={ids} />;
  }
}

function TextControl({ node, ids }: { node: NodeOf<"text-field">; ids: FieldIds }) {
  const { value, set } = useField(node);
  const area = useRef<HTMLTextAreaElement>(null);
  const text = String(value);
  const shared = {
    ...ids,
    value: text,
    onChange: set,
    hint: node.hint ?? undefined,
    "aria-label": node.label ? undefined : (node.hint ?? "Text"),
  };
  if (!node.lines && !node.markdown) return <TextInput {...shared} secret={node.secret} />;
  if (!node.markdown) return <TextArea {...shared} ref={area} />;

  const wrap = (before: string, after: string, isLine = false) => {
    const field = area.current;
    if (!field) return;
    const { selectionStart: start, selectionEnd: end } = field;
    const from = isLine ? text.lastIndexOf("\n", start - 1) + 1 : start;
    const inner = text.slice(from, end);
    const changed = isLine ? inner.replace(/^/gm, before) : before + inner + after;
    set(text.slice(0, from) + changed + text.slice(end));
    requestAnimationFrame(() => {
      field.focus();
      const caret = isLine ? from + changed.length : from + before.length + inner.length;
      field.setSelectionRange(isLine ? caret : from + before.length, caret);
    });
  };
  return (
    <div className="markdown-field">
      <div className="markdown-tools" role="group" aria-label="Format the text">
        <Button kind="quiet" size="small" icon={Bold} iconOnly onPress={() => wrap("**", "**")}>
          Bold
        </Button>
        <Button kind="quiet" size="small" icon={Italic} iconOnly onPress={() => wrap("*", "*")}>
          Italic
        </Button>
        <Button kind="quiet" size="small" icon={Link} iconOnly onPress={() => wrap("[", "]()")}>
          Link
        </Button>
        <Button kind="quiet" size="small" icon={List} iconOnly onPress={() => wrap("- ", "", true)}>
          List
        </Button>
      </div>
      <TextArea {...shared} ref={area} />
    </div>
  );
}

function useOptions(node: NodeOf<"dropdown"> | NodeOf<"tag-picker">): Option[] {
  const { model } = useView();
  return optionsOf(model.nodes, node).map(({ value, title, heading, node: item }) => ({
    value,
    title,
    heading,
    keywords: item.keywords,
    picture: item.picture && <PictureView picture={item.picture} />,
  }));
}

/** The choice at the end of the search line of a list. */
export function HeadDropdown(props: { node: NodeOf<"dropdown">; openRequest: number }) {
  return (
    <div {...useKeyboardIn(props.node)}>
      <DropdownControl {...props} />
    </div>
  );
}

/** One choice, in a form or at the end of the search line. */
function DropdownControl({
  node,
  ids = {},
  openRequest,
}: {
  node: NodeOf<"dropdown">;
  ids?: Partial<FieldIds>;
  openRequest?: number;
}) {
  const { model } = useView();
  const { value, set } = useField(node);
  const options = useOptions(node);
  const { search } = node;
  const handler = search?.on_change;
  return (
    <Select
      {...ids}
      options={options}
      value={[String(value)]}
      onChoose={set}
      loading={node.loading && options.length === 0}
      name={ids["aria-labelledby"] ? undefined : (node.label ?? node.info ?? "Filter")}
      openRequest={openRequest ?? 0}
      {...(search && {
        search: {
          hint: search.hint ?? "Find a choice",
          ownerFilters: search.filter === "owner",
          onType: handler
            ? (text: string) => model.use(handler, { kind: "value", value: text })
            : undefined,
        },
      })}
    />
  );
}

function asTexts(value: Value): string[] {
  return Array.isArray(value) ? value.map(String) : [];
}

function TagControl({ node, ids }: { node: NodeOf<"tag-picker">; ids: FieldIds }) {
  const { value, set } = useField(node);
  const options = useOptions(node);
  const chosen = asTexts(value);
  const toggle = (one: string) =>
    set(chosen.includes(one) ? chosen.filter((other) => other !== one) : [...chosen, one]);
  return (
    <div className="picked">
      {chosen.length > 0 && (
        <ul className="picked-list">
          {chosen.map((one) => {
            const option = options.find((other) => other.value === one);
            return (
              <li key={one} className="tag">
                {option?.picture}
                <span>{option?.title ?? one}</span>
                <TakeAway what={option?.title ?? one} onPress={() => toggle(one)} />
              </li>
            );
          })}
        </ul>
      )}
      <Select
        {...ids}
        options={options}
        value={chosen}
        several
        onChoose={toggle}
        search={{ hint: "Find a choice", ownerFilters: false }}
        name={node.label ? undefined : (node.hint ?? "Choices")}
      >
        <span className="select-value" data-empty>
          <Icon of={Plus} />
          <span className="select-words">{node.hint ?? "Add"}</span>
        </span>
      </Select>
    </div>
  );
}

function TakeAway({ what, onPress }: { what: string; onPress: () => void }) {
  return (
    <button type="button" tabIndex={0} className="take-away" title={`Take ${what} away`} onClick={onPress}>
      <Icon of={X} />
      <span className="unseen">Take {what} away</span>
    </button>
  );
}

/** Full paths to type or paste. Sneck has no dialog for it yet, and the field
 * says how to get a path. */
function FileControl({ node, ids }: { node: NodeOf<"file-picker">; ids: FieldIds }) {
  const { value, set, setProblem, showProblem, resets } = useField(node);
  const { system } = useSurroundings();
  const [text, setText] = useState("");
  useEffect(() => setText(""), [resets]);
  const paths = asTexts(value);
  const what = !node.files ? "folder" : node.folders ? "file or folder" : "file";
  const isFull = (path: string) =>
    system === "windows" ? /^(?:[a-z]:[\\/]|\\\\)/i.test(path) : path.startsWith("/");
  const example = system === "windows" ? "C:\\Users\\Public\\list.txt" : "/Users/Shared/list.txt";

  const change = (next: string) => {
    setText(next);
    const found = pathsIn(next);
    if (found.length === 0) setProblem(undefined);
    else if (found.every(isFull)) setProblem("Press Add to use this path");
    else setProblem(`Use the full path, such as ${example}`);
  };
  const add = () => {
    const found = pathsIn(text);
    if (found.length === 0 || !found.every(isFull)) {
      showProblem();
      return;
    }
    change("");
    set(node.several ? [...new Set([...paths, ...found])] : found.slice(-1));
  };
  const latest = useRef(add);
  useLayoutEffect(() => {
    latest.current = add;
  });
  return (
    <div
      className="picked"
      onBlur={(event) => {
        // Nobody types a path to leave it out.
        if (hasLeft(event)) whenLeaving(() => latest.current());
      }}
    >
      {paths.length > 0 && (
        <ul className="picked-files">
          {paths.map((path) => (
            <li key={path} className="picked-file">
              <Icon of={node.files ? FileText : Folder} />
              <span className="exact picked-path">{path}</span>
              <TakeAway what={path} onPress={() => set(paths.filter((one) => one !== path))} />
            </li>
          ))}
        </ul>
      )}
      {(node.several || paths.length === 0) && (
        <div className="input-with-button">
          <TextInput
            {...ids}
            aria-label={node.label ? undefined : `Path of a ${what}`}
            exact
            value={text}
            hint={`Paste the path of a ${what}`}
            onChange={change}
          />
          <Button icon={Plus} onPress={add}>
            Add
          </Button>
        </div>
      )}
    </div>
  );
}

/** One path in each line, as they are copied. Windows puts quotes around them. */
function pathsIn(text: string): string[] {
  return text
    .split("\n")
    .map((line) => line.trim().replace(/^"(.*)"$/, "$1"))
    .filter((line) => line !== "");
}
