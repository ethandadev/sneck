import type { Settings, ThemeChoice } from "@sneck/contracts";
import { CircleAlert, ClipboardList, type LucideIcon, RotateCw, Search, SunMoon } from "lucide-react";
import { type ReactNode, useEffect, useState, useSyncExternalStore } from "react";
import { explain } from "../core/problem";
import { useSurroundings } from "../core/system";
import { useKeys } from "../keys/desk";
import { movePart } from "../keys/parts";
import { Button } from "../kit/Button";
import { Checkbox } from "../kit/Checkbox";
import { Field, TextInput } from "../kit/Field";
import { Icon } from "../kit/Icon";
import { Select } from "../kit/Select";
import { FailedState, Skeleton } from "../kit/State";
import type { SettingsModel } from "./settings";

type Section = "look" | "search" | "clipboard";

interface SectionInfo {
  id: Section;
  title: string;
  icon: LucideIcon;
  keys: (keyof Settings)[];
}

const sections: SectionInfo[] = [
  { id: "look", title: "Look", icon: SunMoon, keys: ["look.theme"] },
  { id: "search", title: "Search", icon: Search, keys: ["search.funny-actions"] },
  {
    id: "clipboard",
    title: "Clipboard history",
    icon: ClipboardList,
    keys: ["clipboard.keep", "clipboard.image-megabytes"],
  },
];

/** The settings. Each change is saved at once. */
export function SettingsPage({ model }: { model: SettingsModel }) {
  useSyncExternalStore(model.subscribe, model.version);
  const [open, setOpen] = useState<Section>("look");
  useEffect(() => void model.load(), [model]);
  useKeys({
    place: "settings",
    act: (intent) => movePart(intent === "previous-part" ? -1 : 1),
  });
  const title = sections.find(({ id }) => id === open)?.title;
  return (
    <div className="settings">
      <nav className="settings-nav" aria-label="Settings" data-part>
        <ul>
          {sections.map((section) => (
            <li key={section.id}>
              <SectionLink
                section={section}
                isOpen={section.id === open}
                isWrong={section.keys.some((key) => model.problems[key] || model.failed.has(key))}
                onOpen={() => setOpen(section.id)}
              />
            </li>
          ))}
        </ul>
      </nav>
      <main className="settings-page" data-part>
        <h1 className="head-title">{title}</h1>
        {model.state === "loading" && (
          <div aria-busy>
            <span className="unseen" role="status">
              Loading the settings
            </span>
            <Skeleton shape="fields" count={open === "clipboard" ? 2 : 1} />
          </div>
        )}
        {model.state === "failed" && model.problem && (
          <FailedState problem={model.problem} onRetry={() => void model.load()} />
        )}
        {model.state === "ready" && (
          <div className="settings-fields">
            {open === "look" && <Look model={model} />}
            {open === "search" && <SearchSettings model={model} />}
            {open === "clipboard" && <Clipboard model={model} />}
          </div>
        )}
      </main>
    </div>
  );
}

function SectionLink({
  section: { title, icon },
  isOpen,
  isWrong,
  onOpen,
}: {
  section: SectionInfo;
  isOpen: boolean;
  isWrong: boolean;
  onOpen: () => void;
}) {
  return (
    <button
      type="button"
      tabIndex={0}
      className="settings-link"
      aria-current={isOpen ? "page" : undefined}
      onClick={onOpen}
    >
      {/* The warning takes the place of the icon, so the name never gets
          narrower and breaks. */}
      <span className={isWrong ? "settings-wrong" : undefined}>
        <Icon of={isWrong ? CircleAlert : icon} />
      </span>
      <span className="settings-name">
        {title}
        {isWrong && <span className="unseen">, something is wrong here</span>}
      </span>
    </button>
  );
}

const themes: { value: ThemeChoice; title: string }[] = [
  { value: "system", title: "Same as the system" },
  { value: "light", title: "Light" },
  { value: "dark", title: "Dark" },
];

function Look({ model }: { model: SettingsModel }) {
  return (
    <Setting model={model} of="look.theme" repair="Pick a theme to replace it.">
      {(error) => (
        <Field label="Theme" error={error}>
          {(ids) => (
            <Select
              {...ids}
              options={themes}
              // Nothing is chosen while the file says something else, so that
              // every theme can be picked to replace it.
              value={model.problems["look.theme"] ? [] : [model.values["look.theme"] ?? "system"]}
              onChoose={(value) => void model.change("look.theme", value as ThemeChoice)}
            />
          )}
        </Field>
      )}
    </Setting>
  );
}

function SearchSettings({ model }: { model: SettingsModel }) {
  const key = "search.funny-actions";
  return (
    <Setting model={model} of={key} repair="Press the box to replace it.">
      {(error) => (
        <Field error={error} info="Such as flipping a coin or growing a plant. Off hides all 30.">
          {(ids) => (
            <Checkbox
              checked={model.values[key] ?? true}
              describedBy={ids["aria-describedby"]}
              isInvalid={error !== undefined}
              onChange={(checked) => void model.change(key, checked)}
            >
              Show the funny actions
            </Checkbox>
          )}
        </Field>
      )}
    </Setting>
  );
}

function Clipboard({ model }: { model: SettingsModel }) {
  const keeps = model.values["clipboard.keep"] ?? true;
  return (
    <>
      <Setting
        model={model}
        of="clipboard.keep"
        repair="Tick the box to keep what you copy."
      >
        {(error) => (
          <Field
            error={error}
            info="What you copy stays on this computer, in an encrypted file."
          >
            {(ids) => (
              <Checkbox
                checked={keeps}
                describedBy={ids["aria-describedby"]}
                isInvalid={error !== undefined}
                onChange={(checked) => void model.change("clipboard.keep", checked)}
              >
                Remember what I copy
              </Checkbox>
            )}
          </Field>
        )}
      </Setting>
      <Setting
        model={model}
        of="clipboard.image-megabytes"
        repair="Type a number to replace it."
      >
        {(error) => <Megabytes model={model} error={error} />}
      </Setting>
    </>
  );
}

/** Saves when the person is done with it, because half a number is no number. */
function Megabytes({ model, error }: { model: SettingsModel; error: string | undefined }) {
  const key = "clipboard.image-megabytes";
  const saved = String(model.values[key] ?? "");
  const [text, setText] = useState(saved);
  // Passing through the field replaces nothing, also not a damaged value.
  const [isTyped, setIsTyped] = useState(false);
  const [problem, setProblem] = useState<string>();
  useEffect(() => setText(saved), [saved]);
  const save = () => {
    const value = Number(text.trim());
    if (!/^\d+$/.test(text.trim()) || value > 4_294_967_295) {
      setProblem("Type a whole number, such as 2048");
      return;
    }
    setProblem(undefined);
    if (isTyped && (String(value) !== saved || model.problems[key])) {
      void model.change(key, value);
    }
    setIsTyped(false);
  };
  return (
    <Field
      label="Room for copied pictures, in megabytes"
      loading={model.saving.has(key)}
      error={problem ?? error}
      info="When it is full, the oldest pictures go first."
    >
      {(ids) => (
        <TextInput
          {...ids}
          value={text}
          inputMode="numeric"
          onChange={(next) => {
            setText(next);
            setIsTyped(true);
            setProblem(undefined);
          }}
          onLeave={save}
        />
      )}
    </Field>
  );
}

/** What is wrong with a setting: in the file, or because it was not saved. */
function Setting({
  model,
  of,
  repair,
  children,
}: {
  model: SettingsModel;
  of: keyof Settings;
  /** What to do about a value in the file that cannot be read. */
  repair: string;
  children: (error: string | undefined) => ReactNode;
}) {
  const surroundings = useSurroundings();
  const failed = model.failed.get(of);
  const explained = failed && explain(failed.problem, surroundings);
  const damaged = model.problems[of];
  const error = explained
    ? `${explained.title}. ${explained.detail ?? "Nothing was saved."}`
    : damaged && `${sentenceOf(damaged)} ${repair}`;
  return (
    <div className="setting">
      {children(error)}
      {failed && (
        <Button size="small" icon={RotateCw} onPress={failed.retry}>
          Try again
        </Button>
      )}
    </div>
  );
}

/** Our own sentences start with a capital letter. The others come from the
 * reader of the file, which ends them with a line break. */
function sentenceOf(problem: string): string {
  const words = problem.trim().replace(/\.$/, "");
  return /^\p{Lu}/u.test(words) ? `${words}.` : `The saved value cannot be read: ${words}.`;
}
