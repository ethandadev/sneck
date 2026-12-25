// Written by crates/contracts from the Rust types. Do not edit it by hand.
// SNECK_WRITE=1 scripts/with-compile-lock.sh cargo test -p sneck-contracts --test wire

export const PROTOCOL = 1;
export const MOST_OPEN_REQUESTS = 256;
export const INTERFACE_LIMIT = 16777216;
export const EXTENSION_LIMIT = 16777216;
export const BUILDER_LIMIT = 4194304;
export const MOST_NODES = 20000;
export const DEEPEST_NODE = 15;
export const DEEPEST_MENU = 3;
export const LARGEST_PICTURE = 262144;
export const MOST_BUTTONS = 2;
export const HIGHEST_STRIP = 192;
export const HOLD_MS = 1200;
export const CARD_DEAF_MS = 700;
export const APPROVAL_LIFETIME_MS = 300000;
export const PICTURE_SCHEME = "sneck-picture";

/** Each design token and the custom property that holds its value. */
export const tokens = {
  "ground.inside": "--sneck-ground-inside",
  "ground.outside": "--sneck-ground-outside",
  "ground.hover": "--sneck-ground-hover",
  "ground.menu": "--sneck-ground-menu",
  "text": "--sneck-text",
  "text.secondary": "--sneck-text-secondary",
  "text.outside": "--sneck-text-outside",
  "text.on-ink": "--sneck-text-on-ink",
  "border.control": "--sneck-border-control",
  "line": "--sneck-line",
  "focus": "--sneck-focus",
  "ink": "--sneck-ink",
  "ink.hover": "--sneck-ink-hover",
  "ink.pressed": "--sneck-ink-pressed",
  "leave": "--sneck-leave",
  "leave.hover": "--sneck-leave-hover",
  "leave.pressed": "--sneck-leave-pressed",
  "leave.mark": "--sneck-leave-mark",
  "danger": "--sneck-danger",
  "danger.soft": "--sneck-danger-soft",
  "danger.hold": "--sneck-danger-hold",
  "warning": "--sneck-warning",
  "warning.soft": "--sneck-warning-soft",
  "success": "--sneck-success",
  "success.soft": "--sneck-success-soft",
  "space.1": "--sneck-space-1",
  "space.2": "--sneck-space-2",
  "space.3": "--sneck-space-3",
  "space.4": "--sneck-space-4",
  "space.5": "--sneck-space-5",
  "space.6": "--sneck-space-6",
  "space.7": "--sneck-space-7",
  "space.8": "--sneck-space-8",
  "space.9": "--sneck-space-9",
  "space.10": "--sneck-space-10",
  "control.small": "--sneck-control-small",
  "control.medium": "--sneck-control-medium",
  "control.large": "--sneck-control-large",
  "radius.control": "--sneck-radius-control",
  "radius.menu": "--sneck-radius-menu",
  "radius.window": "--sneck-radius-window",
  "shadow.none": "--sneck-shadow-none",
  "shadow.low": "--sneck-shadow-low",
  "shadow.middle": "--sneck-shadow-middle",
  "shadow.high": "--sneck-shadow-high",
  "font.reading": "--sneck-font-reading",
  "font.exact": "--sneck-font-exact",
  "size.note": "--sneck-size-note",
  "size.small": "--sneck-size-small",
  "size.body": "--sneck-size-body",
  "size.title": "--sneck-size-title",
  "size.search": "--sneck-size-search",
  "size.display": "--sneck-size-display",
  "weight.regular": "--sneck-weight-regular",
  "weight.strong": "--sneck-weight-strong",
  "icon.size": "--sneck-icon-size",
  "icon.stroke": "--sneck-icon-stroke",
  "window.width": "--sneck-window-width",
  "window.height": "--sneck-window-height",
  "window.inside": "--sneck-window-inside",
  "window.outside": "--sneck-window-outside",
  "window.row": "--sneck-window-row",
  "motion.step": "--sneck-motion-step",
  "motion.open": "--sneck-motion-open",
  "motion.cross": "--sneck-motion-cross",
  "motion.release": "--sneck-motion-release",
  "motion.reduced": "--sneck-motion-reduced",
} as const;

export type ColorToken = "ground.inside" | "ground.outside" | "ground.hover" | "ground.menu" | "text" | "text.secondary" | "text.outside" | "text.on-ink" | "border.control" | "line" | "focus" | "ink" | "ink.hover" | "ink.pressed" | "leave" | "leave.hover" | "leave.pressed" | "leave.mark" | "danger" | "danger.soft" | "danger.hold" | "warning" | "warning.soft" | "success" | "success.soft";
export type SpaceToken = "space.1" | "space.2" | "space.3" | "space.4" | "space.5" | "space.6" | "space.7" | "space.8" | "space.9" | "space.10";
export type ControlToken = "control.small" | "control.medium" | "control.large";
export type RadiusToken = "radius.control" | "radius.menu" | "radius.window";
export type ShadowToken = "shadow.none" | "shadow.low" | "shadow.middle" | "shadow.high";
export type FontToken = "font.reading" | "font.exact";
export type SizeToken = "size.note" | "size.small" | "size.body" | "size.title" | "size.search" | "size.display";
export type WeightToken = "weight.regular" | "weight.strong";
export type IconToken = "icon.size" | "icon.stroke";
export type WindowToken = "window.width" | "window.height" | "window.inside" | "window.outside" | "window.row";
export type MotionToken = "motion.step" | "motion.open" | "motion.cross" | "motion.release" | "motion.reduced";

export type InterfaceRequests = {
  "hello": {
    from: "launcher" | "main-window" | "settings-window" | "approval-window" | "overlay-window" | "strip-window" | "extension" | "builder";
    params: Hello;
    reply: Welcome;
  };
  "app.run": {
    from: "main-window" | "settings-window";
    params: RunLauncherCommand;
    reply: LauncherCommandRan;
  };
  "approval.answer": {
    from: "approval-window";
    params: AnswerApproval;
    reply: ApprovalTaken;
  };
  "approval.answer-result": {
    from: "approval-window";
    params: AnswerResult;
    reply: ApprovalTaken;
  };
  "operation.start-item": {
    from: "main-window";
    params: StartItem;
    reply: Started;
  };
  "operation.start": {
    from: "main-window";
    params: StartOperation;
    reply: Started;
  };
  "operation.confirm": {
    from: "main-window";
    params: ConfirmPrepared;
    reply: Started;
  };
  "operation.undo": {
    from: "main-window" | "strip-window";
    params: Undo;
    reply: Started;
  };
  "search.query": {
    from: "main-window";
    params: SearchQuery;
    reply: SearchResults;
  };
  "settings.read": {
    from: "main-window" | "settings-window";
    params: ReadSettings;
    reply: AllSettings;
  };
  "settings.change": {
    from: "settings-window";
    params: ChangeSetting;
    reply: AllSettings;
  };
  "view.used": {
    from: "main-window";
    params: ViewUsed;
    reply: Started;
  };
  "view.restart": {
    from: "main-window";
    params: RestartView;
    reply: Started;
  };
  "view.pick-files": {
    from: "main-window";
    params: PickFiles;
    reply: PickedFiles;
  };
  "window.clear": {
    from: "launcher";
    params: ClearWindow;
    reply: Cleared;
  };
};

export type InterfaceNotices = {
  "cancel": {
    from: "launcher" | "main-window" | "settings-window" | "approval-window" | "overlay-window" | "strip-window" | "extension" | "builder";
    params: Cancel;
  };
  "approval.show": {
    from: "launcher";
    params: ShowApproval;
  };
  "approval.shown": {
    from: "approval-window";
    params: ApprovalShown;
  };
  "approval.close": {
    from: "launcher";
    params: CloseApproval;
  };
  "approval.hold": {
    from: "approval-window";
    params: ApprovalHold;
  };
  "approval.show-result": {
    from: "launcher";
    params: ShowResult;
  };
  "approval.result-shown": {
    from: "approval-window";
    params: ResultShown;
  };
  "approval.close-result": {
    from: "launcher";
    params: CloseResult;
  };
  "operation.shown": {
    from: "main-window";
    params: PreparedShown;
  };
  "operation.hold": {
    from: "main-window";
    params: HoldChanged;
  };
  "operation.drop": {
    from: "main-window";
    params: DropPrepared;
  };
  "operation.sent": {
    from: "launcher";
    params: Sent;
  };
  "overlay.draw": {
    from: "launcher";
    params: DrawOverlay;
  };
  "search.results": {
    from: "launcher";
    params: SearchResults;
  };
  "search.clear": {
    from: "launcher";
    params: ClearSearch;
  };
  "strip.show": {
    from: "launcher";
    params: ShowStrip;
  };
  "strip.gone": {
    from: "strip-window";
    params: StripGone;
  };
  "strip.size": {
    from: "strip-window";
    params: StripSize;
  };
  "view.opened": {
    from: "launcher";
    params: ViewOpened;
  };
  "view.changed": {
    from: "launcher";
    params: ViewChanged;
  };
  "view.closed": {
    from: "launcher";
    params: ViewClosed;
  };
  "view.toast": {
    from: "launcher";
    params: ToastChanged;
  };
  "view.toast-closed": {
    from: "main-window";
    params: ToastClosed;
  };
  "view.leave": {
    from: "main-window";
    params: LeaveView;
  };
  "view.lost": {
    from: "main-window";
    params: ViewLost;
  };
  "view.open-link": {
    from: "main-window";
    params: OpenViewLink;
  };
  "window.shown": {
    from: "launcher";
    params: WindowShown;
  };
  "window.hide": {
    from: "main-window";
    params: HideWindow;
  };
  "window.look-changed": {
    from: "launcher";
    params: LookChanged;
  };
  "window.ask-permission": {
    from: "main-window" | "settings-window";
    params: AskPermission;
  };
};

export type ExtensionRequests = {
  "hello": {
    from: "launcher" | "main-window" | "settings-window" | "approval-window" | "overlay-window" | "strip-window" | "extension" | "builder";
    params: Hello;
    reply: Welcome;
  };
  "apps.list": {
    from: "extension";
    params: ListApps;
    reply: AppList;
  };
  "apps.front": {
    from: "extension";
    params: FrontApp;
    reply: AppInfo;
  };
  "apps.open": {
    from: "extension";
    params: OpenThing;
    reply: Happened;
  };
  "apps.usual": {
    from: "extension";
    params: FindUsualApp;
    reply: UsualApp;
  };
  "clipboard.read": {
    from: "extension";
    params: ReadClipboard;
    reply: ClipboardItem;
  };
  "clipboard.copy": {
    from: "extension";
    params: CopyToClipboard;
    reply: Happened;
  };
  "clipboard.paste": {
    from: "extension";
    params: PasteText;
    reply: Happened;
  };
  "clipboard.clear": {
    from: "extension";
    params: ClearClipboard;
    reply: Happened;
  };
  "clipboard.read-selection": {
    from: "extension";
    params: ReadSelection;
    reply: SelectedText;
  };
  "command.run": {
    from: "launcher";
    params: RunCommand;
    reply: Ended;
  };
  "command.run-tool": {
    from: "launcher";
    params: RunTool;
    reply: ToolResult;
  };
  "command.launch": {
    from: "extension";
    params: LaunchCommand;
    reply: Launched;
  };
  "files.selected": {
    from: "extension";
    params: SelectedFiles;
    reply: FileList;
  };
  "files.reveal": {
    from: "extension";
    params: RevealFile;
    reply: Happened;
  };
  "files.trash": {
    from: "extension";
    params: TrashFiles;
    reply: Happened;
  };
  "offer.quick-link": {
    from: "extension";
    params: OfferQuickLink;
    reply: Happened;
  };
  "offer.snippet": {
    from: "extension";
    params: OfferSnippet;
    reply: Happened;
  };
  "storage.read": {
    from: "extension";
    params: ReadStorage;
    reply: StoredValues;
  };
  "storage.change": {
    from: "extension";
    params: ChangeStorage;
    reply: Happened;
  };
  "storage.clear": {
    from: "extension";
    params: ClearStorage;
    reply: Happened;
  };
  "window.close": {
    from: "extension";
    params: CloseWindow;
    reply: Happened;
  };
  "window.leave": {
    from: "extension";
    params: LeaveCommand;
    reply: Happened;
  };
  "window.say": {
    from: "extension";
    params: SayBriefly;
    reply: Happened;
  };
  "window.clear-search": {
    from: "extension";
    params: ClearOwnSearch;
    reply: Happened;
  };
  "window.open-preferences": {
    from: "extension";
    params: OpenPreferences;
    reply: Happened;
  };
};

export type ExtensionNotices = {
  "cancel": {
    from: "launcher" | "main-window" | "settings-window" | "approval-window" | "overlay-window" | "strip-window" | "extension" | "builder";
    params: Cancel;
  };
  "command.stop": {
    from: "launcher";
    params: StopCommand;
  };
  "command.failed": {
    from: "extension";
    params: CommandFailed;
  };
  "command.describe": {
    from: "extension";
    params: DescribeCommand;
  };
  "view.changed": {
    from: "extension";
    params: ExtensionViewChanged;
  };
  "view.toast": {
    from: "extension";
    params: ExtensionToastChanged;
  };
  "view.toast-closed": {
    from: "launcher";
    params: ExtensionToastClosed;
  };
  "view.used": {
    from: "launcher";
    params: ExtensionViewUsed;
  };
  "view.back": {
    from: "launcher";
    params: GoBack;
  };
  "window.message-gone": {
    from: "launcher";
    params: MessageGone;
  };
};

export type BuilderRequests = {
  "hello": {
    from: "launcher" | "main-window" | "settings-window" | "approval-window" | "overlay-window" | "strip-window" | "extension" | "builder";
    params: Hello;
    reply: Welcome;
  };
  "build.extension": {
    from: "launcher";
    params: BuildExtension;
    reply: BuildReport;
  };
};

export type BuilderNotices = {
  "cancel": {
    from: "launcher" | "main-window" | "settings-window" | "approval-window" | "overlay-window" | "strip-window" | "extension" | "builder";
    params: Cancel;
  };
  "build.progress": {
    from: "builder";
    params: BuildProgress;
  };
};

/** Every setting by its key. */
export type Settings = {
  "ai.relaxed-reading": boolean;
  "clipboard.image-megabytes": number;
  "clipboard.keep": boolean;
  "clipboard.skipped-apps": Array<AppId>;
  "color.format": ColorFormat;
  "hotkey.open": KeyCombo;
  "look.theme": ThemeChoice;
  "notes.file": string;
  "search.funny-actions": boolean;
  "terminal.app": string;
  "units.temperature": TemperatureChoice;
  "units.us-or-uk": UsOrUk;
  "window.glass": boolean;
};

/**
 * Something small at the end of a row.
 */
export type Accessory = { text?: string | null,
/**
 * Shown as a short age, such as "3 d".
 */
date?: Timestamp | null, picture?: Picture | null, tint?: Tint | null,
/**
 * Drawn with a background.
 */
is_tag: boolean, hint?: string | null, };

/**
 * An action, for example `clean-a-link`, or the name of an extension's tool.
 * The ids in the catalog are held to a stricter rule by `ActionSpec::faults`.
 */
export type ActionId = string;

export type ActionKind = "useful" | "funny" | "core";

/**
 * What can be done with an item or a page. Enter runs the first action.
 */
export type ActionPanel = { title?: string | null, };

/**
 * One entry of the registry. Search, settings, the AI and the tests all read
 * this same entry, from one table in `crates/actions/catalog.toml`.
 */
export type ActionSpec = {
/**
 * 1 to 100. An action of kind `core` has none.
 */
number?: number | null, id: ActionId, title: PerSystem<string>,
/**
 * What it does, in one plain sentence without a period at the end.
 */
does: PerSystem<string>,
/**
 * The word on the bar, which says what Enter does here, such as "Show",
 * "Copy" or "Empty". It becomes `enter` of the row.
 */
enter: PerSystem<string>,
/**
 * A Lucide icon by its name, such as `lock-keyhole`. It becomes the picture
 * of the row.
 */
icon: string, keywords: Array<string>, kind: ActionKind, group: Group, view: ViewKind,
/**
 * How far Enter reaches, which is how far the first operation reaches.
 */
reach: Reach,
/**
 * Whether some change it makes can be taken back.
 */
undo: boolean, platforms: Array<System>,
/**
 * Sources to name, such as whose rates are used.
 */
credits: Array<string>,
/**
 * Enter runs the first one.
 */
operations: Array<OperationSpec>, };

export type AiUse = "no" | "offered" | "always-asks";

/**
 * A question that has to be answered before anything else. It never stands in
 * for an approval.
 */
export type Alert = { title: string, text?: string | null, picture?: Picture | null,
/**
 * The words on the button for yes.
 */
yes: string, yes_is_danger: boolean, no: string,
/**
 * The button for no does the harm, as in "Keep" and "Delete all".
 */
no_is_danger: boolean,
/**
 * Offers not to ask again. The owner keeps the choice.
 */
can_remember: boolean,
/**
 * Gets `answer`. Esc means no, but it does nothing with `no_is_danger`,
 * because closing something must never do harm.
 */
on_answer: HandlerId, };

/**
 * Every setting by its key, with the default where the file has none.
 */
export type AllSettings = {
/**
 * Read it as `Partial<Settings>`.
 */
values: { [key in string]: Json },
/**
 * What is wrong in a file, by the key it is about.
 */
problems: { [key in string]: string }, };

/**
 * Works once for each card, and is sent when a key or button goes down. For a
 * step that destroys something, a yes counts only after a complete hold, and
 * each hold counts once. After one that was too short, and after a press that
 * was too early, the card goes on waiting and the reply is the problem
 * `NotApproved`.
 */
export type AnswerApproval = { id: ApprovalId, choice: ApprovalChoice, };

/**
 * Works once for each result, and is sent when a key or button goes down. After
 * a press that was too early the result goes on waiting, and the reply is the
 * problem `NotApproved`.
 */
export type AnswerResult = { chat: ConversationId, tool_call: ToolCallId,
/**
 * `false` keeps it. The model then hears that the person kept the result and
 * nothing else about it.
 */
send: boolean, };

/**
 * How the system names an app: a bundle id, an app model id or a path that
 * `is_local_path` accepts. Windows also lists links to web pages among the
 * apps, with the address as the id, or the file with the link in it. Those
 * are no apps and are refused.
 */
export type AppId = string;

/**
 * An app that can be opened.
 */
export type AppInfo = { id: AppId, name: string,
/**
 * Windows apps from the store have none that another program can use.
 */
path?: string | null, };

export type AppList = { apps: Array<AppInfo>, };

/**
 * Everything the approval window shows.
 */
export type ApprovalCard = { id: ApprovalId,
/**
 * The start of the hash. The log shows the same number.
 */
number: string, reach: Reach, expires_at: Timestamp, call: ResolvedCall, question: ApprovalQuestion, };

export type ApprovalChoice = "run-and-show" | "run-and-send" | "skip" | "stop";

export type ApprovalError = "missing" | "held-too-short" | "too-early" | "expired" | "other-call" | "other-step";

/**
 * The key or button that destroys was pressed or let go. The launcher measures
 * the time itself. A key that was already down when the card appeared, and
 * whatever it repeats, is no press and is not reported.
 */
export type ApprovalHold = { id: ApprovalId, held: boolean, };

/**
 * An approval that waits for an answer. Says nothing about the call.
 */
export type ApprovalId = string;

/**
 * What the card says around the call. Code writes every word of it except
 * `asked`.
 */
export type ApprovalQuestion = {
/**
 * The person's own words that started this.
 */
asked: string,
/**
 * The model that wants to run it, such as "Claude".
 */
model: string,
/**
 * What went before in this chain, in its order, beginning with the question
 * itself. A step that changed nothing and sent nothing is not here, whether
 * it failed or the person declined it.
 */
earlier: Array<EarlierStep>,
/**
 * Counts from 1.
 */
step: number, title: string,
/**
 * Where the result would go if it is sent on. Nothing only if the model runs
 * on this computer, which `Destination::is_this_computer` says for its
 * address. A model on another computer at home is named with its port, and
 * the card says of it too that the result leaves this computer. If a program
 * here passes the text on, as Ollama does for its cloud models, the host
 * behind it is named.
 */
result_goes_to?: Destination | null,
/**
 * In this order. The card opens with none of them selected.
 */
choices: Array<ApprovalChoice>, };

/**
 * The whole card is on the screen now, for the first time or again after it was
 * covered. The launcher refuses every answer that began before this or within
 * `CARD_DEAF` after it.
 */
export type ApprovalShown = { id: ApprovalId, };

export type ApprovalTaken = Record<symbol, never>;

/**
 * The person wants to give a permission now.
 */
export type AskPermission = { permission: Permission,
/**
 * The one from the problem `PermissionMissing`.
 */
app?: AppInfo | null, };

export type BuildExtension = { extension: ExtensionId,
/**
 * The pinned commit the files come from, as 40 hexadecimal digits.
 */
commit: string,
/**
 * The folder with the sources and their packages. Read only.
 */
source: string,
/**
 * An empty folder for the result.
 */
output: string, system: System,
/**
 * The builder compiles no Swift and no Rust. For code that imports a part
 * that is not here it adds a warning, and calling that part fails.
 */
prebuilt: Array<PrebuiltPart>, };

export type BuildProgress = {
/**
 * What it is doing, such as "Bundling search".
 */
text: string, done: number, total: number, };

export type BuildReport = {
/**
 * The built file of each command, as a path inside the output folder.
 */
commands: { [key in CommandName]: string }, tools: { [key in CommandName]: BuiltTool },
/**
 * Every Raycast address in the code. The person sees them before enabling
 * the extension.
 */
raycast_addresses: Array<string>,
/**
 * What will not work, such as a call that Sneck does not have.
 */
warnings: Array<string>, };

/**
 * An AI tool with what the bundled code no longer says about itself.
 */
export type BuiltTool = { file: string, description?: string | null,
/**
 * A JSON Schema of its input, read from the types in the source.
 */
input: Json,
/**
 * It has a question of its own for the person. Sneck does not show that one,
 * because the approval card asks before every tool.
 */
asks: boolean, };

/**
 * Asks to stop a request from the same sender.
 */
export type Cancel = { id: RequestId, };

/**
 * One way in which a target is not what it was.
 */
export type Change = {
/**
 * The name of the target.
 */
target: string, what: Difference, };

/**
 * Changes one setting and answers with all of them.
 */
export type ChangeSetting = { key: string,
/**
 * Nothing goes back to the default.
 */
value?: Json | null, };

export type ChangeStorage = { key: string,
/**
 * A text, a number or true or false. Nothing removes the key.
 */
value?: Json | null, };

export type Checkbox = {
/**
 * The words beside the box.
 */
text: string, value?: boolean | null, default?: boolean | null,
/**
 * Any text for an extension. A built-in action uses the name of its input.
 */
name: string, label?: string | null,
/**
 * More about it, next to the label.
 */
info?: string | null,
/**
 * What is wrong with the value.
 */
error?: string | null,
/**
 * Starts with the value from last time. Never used for a secret.
 */
remembers: boolean,
/**
 * Gets the value after each change, and once at the start if the window
 * picked one by itself, from last time or because a dropdown always has
 * one.
 */
on_change?: HandlerId | null,
/**
 * Gets the value when the field gets the keyboard.
 */
on_focus?: HandlerId | null,
/**
 * Gets the value when the field loses the keyboard.
 */
on_leave?: HandlerId | null, };

export type Choice = {
/**
 * Never blank, because that is an empty field, and no other one has it.
 */
value: string, title: string, };

export type ClearClipboard = Record<symbol, never>;

export type ClearOwnSearch = {
/**
 * Moves the list back to its top as well.
 */
to_top: boolean, };

/**
 * Empties a search field, because an extension asked for it.
 */
export type ClearSearch = {
/**
 * The main search if it names none.
 */
view?: ViewId | null,
/**
 * Selects the first row again as well.
 */
to_top: boolean, };

export type ClearStorage = Record<symbol, never>;

/**
 * Asks the window to forget everything it shows and raise its `Generation`, so
 * that no late answer brings it back. The launcher hides it after the reply, or
 * after a short time without one.
 */
export type ClearWindow = Record<symbol, never>;

export type Cleared = {
/**
 * What was in the view that was open. The launcher gives it back with
 * `view.opened` if the person should find that view again.
 */
kept?: Kept | null, };

/**
 * Nothing in it if there is no such item or if it was hidden.
 */
export type ClipboardItem = { text?: string | null, html?: string | null,
/**
 * The full path of a copied file.
 */
file?: string | null, };

/**
 * The card is no longer valid: it expired, or the chain was stopped.
 */
export type CloseApproval = { id: ApprovalId, };

/**
 * The result no longer waits, because the chat was stopped or closed.
 */
export type CloseResult = { chat: ConversationId, tool_call: ToolCallId, };

/**
 * Hides the launcher and puts the app before it in front again.
 */
export type CloseWindow = { clears_search: boolean, next_open: NextOpen, };

/**
 * One kind of record in the database.
 */
export type Collection = "journal" | "chats" | "clipboard" | "extension-data" | "network-log" | "search-history" | "plant" | "rates" | "reminders" | "rename-undo" | "saved-lists" | "timers" | "to-dos" | "tracked-time" | "volume-undo" | "weather" | "weather-places";

/**
 * A color as `#RRGGBB`, or as `#RRGGBBAA` with how opaque it is.
 */
export type ColorCode = string;

/**
 * The names are those of the choices in the actions.
 */
export type ColorFormat = "hex" | "rgb" | "hsl" | "oklch";

/**
 * The extension threw something that nothing caught.
 */
export type CommandFailed = { message: string, stack?: string | null, };

export type CommandMode = "view" | "no-view";

/**
 * A command or an AI tool inside an extension.
 */
export type CommandName = string;

/**
 * Runs a prepared call after the second press or the complete hold. Works once,
 * and each press and each hold counts once. After a press that was too early,
 * and after a hold that was too short, the call goes on waiting and the reply
 * is the problem `NotApproved`.
 */
export type ConfirmPrepared = { id: PreparedId, };

/**
 * One chat.
 */
export type ConversationId = string;

export type CopyToClipboard = { item: ClipboardItem,
/**
 * Clipboard histories skip it.
 */
secret: boolean, };

/**
 * Its value is `2026-12-23`, or `2026-12-23T14:00` with a time, in the
 * person's own time zone. An empty text is no date, in both directions.
 */
export type DateField = { value?: string | null, default?: string | null, with_time: boolean,
/**
 * The first moment that can be picked, written like the value. With
 * `with_time`, a day without a time means its start.
 */
earliest?: string | null,
/**
 * The last moment that can be picked. With `with_time`, a day without a time
 * means its end, so whoever means midnight writes `T00:00` behind it.
 */
latest?: string | null,
/**
 * Any text for an extension. A built-in action uses the name of its input.
 */
name: string, label?: string | null,
/**
 * More about it, next to the label.
 */
info?: string | null,
/**
 * What is wrong with the value.
 */
error?: string | null,
/**
 * Starts with the value from last time. Never used for a secret.
 */
remembers: boolean,
/**
 * Gets the value after each change, and once at the start if the window
 * picked one by itself, from last time or because a dropdown always has
 * one.
 */
on_change?: HandlerId | null,
/**
 * Gets the value when the field gets the keyboard.
 */
on_focus?: HandlerId | null,
/**
 * Gets the value when the field loses the keyboard.
 */
on_leave?: HandlerId | null, };

/**
 * Changes the subtitle of this command in the main search.
 */
export type DescribeCommand = {
/**
 * Nothing brings back the usual one.
 */
subtitle?: string | null, };

/**
 * Where something typed can go: a host name, `localhost` or a numeric
 * address, with its port unless that is the usual one.
 */
export type Destination = string;

/**
 * A page to read, or the pane beside a list. Its children come after the
 * Markdown, and `metadata` goes below or beside them.
 */
export type Detail = { title?: string | null,
/**
 * More of it is on its way. If it is a whole page, its owner sets this
 * together with the `LoadState` of the view: true while that is `loading`, or
 * `partial` and still working.
 */
loading: boolean,
/**
 * HTML in it is shown as text.
 */
markdown?: string | null,
/**
 * The pictures that the Markdown shows by their place in this list, the
 * first one with `![words](sneck-picture:/0)`. That is for everything but a
 * plain address on the web: a file, an icon, a picture with a size. They are
 * checked and loaded like all other pictures of a view, so the address
 * needs no check of its own. A number without a picture shows its words.
 */
pictures: Array<MarkdownPicture>,
/**
 * Fetches the pictures that the Markdown names by an address on the web,
 * through the launcher and never from the interface. Without it each of them
 * is a link to press. A picture address can carry away anything that is in
 * the text, so only a view of an extension may set this, and text of a model
 * never does.
 */
loads_pictures: boolean, };

export type Difference = { "kind": "missing" } | { "kind": "new" } | { "kind": "fact", name: string, before?: Value | null, now?: Value | null, };

/**
 * Starts the drawing. The launcher closes the window when the time is over,
 * whether or not anything was drawn.
 */
export type DrawOverlay = { overlay: OverlayRequest, };

/**
 * One of our own drawings: a coin, dice, a plant, a race against a glacier.
 * The interface has the drawing under this name.
 */
export type Drawing = { name: string,
/**
 * The same thing in words, always shown or read aloud.
 */
words: string,
/**
 * What the drawing needs to know, such as which side the coin shows.
 */
values: { [key in string]: Value },
/**
 * Gets what the person did in it, such as a reaction time.
 */
on_result?: HandlerId | null, };

/**
 * The person left without confirming.
 */
export type DropPrepared = { id: PreparedId, };

/**
 * One choice from `dropdown-item` children, in a form or beside the search
 * field of a list. A value from last time counts only if an item still has it.
 */
export type Dropdown = { value?: string | null, default?: string | null, search?: SearchField | null, loading: boolean,
/**
 * Any text for an extension. A built-in action uses the name of its input.
 */
name: string, label?: string | null,
/**
 * More about it, next to the label.
 */
info?: string | null,
/**
 * What is wrong with the value.
 */
error?: string | null,
/**
 * Starts with the value from last time. Never used for a secret.
 */
remembers: boolean,
/**
 * Gets the value after each change, and once at the start if the window
 * picked one by itself, from last time or because a dropdown always has
 * one.
 */
on_change?: HandlerId | null,
/**
 * Gets the value when the field gets the keyboard.
 */
on_focus?: HandlerId | null,
/**
 * Gets the value when the field loses the keyboard.
 */
on_leave?: HandlerId | null, };

export type DropdownItem = { value: string, title: string, picture?: Picture | null, keywords: Array<string>, };

export type EarlierStep = { title: string,
/**
 * Only one that worked is called done.
 */
ended: StepEnd,
/**
 * When something of it left the computer, also if the step failed after
 * that. Nothing if nothing left.
 */
left_at?: Timestamp | null, };

/**
 * What a button or a key in a view of our own does.
 */
export type Effect = {
/**
 * The length of the bar on it.
 */
reach: Reach,
/**
 * As a sentence. `Screen::on` gets it from the action.
 */
does: string,
/**
 * The fields whose content it sends away.
 */
leaves: Array<FieldName>, };

/**
 * What a list or a grid shows when it has nothing.
 */
export type Empty = {
/**
 * Without a title and a text the window uses its own words, such as
 * "Nothing found" after a search.
 */
title?: string | null, text?: string | null, picture?: Picture | null, };

export type Ended = Record<symbol, never>;

export type EventValue = { "kind": "none" } | { "kind": "value", value: Value, } | { "kind": "form", values: { [key in string]: Value }, } | { "kind": "answer", yes: boolean, remember: boolean, };

/**
 * Text shown exactly as it is, with nothing cut or tidied up.
 */
export type ExactText = { label?: string | null, text: string,
/**
 * Uses the font that keeps `1`, `l` and `I` apart.
 */
monospaced: boolean,
/**
 * In order of their start. They can lie inside one another.
 */
marks: Array<Mark>, };

/**
 * An extension's folder name in the public repository. Some have capitals,
 * so see `ExtensionId::folder` for the name on this computer.
 */
export type ExtensionId = string;

/**
 * How extensions name each other.
 */
export type ExtensionName = { owner: ManifestName, name: ManifestName, };

/**
 * What every extension gets before its code is loaded, because some of its
 * calls cannot wait for an answer.
 */
export type ExtensionStart = { extension: ExtensionId,
/**
 * What its manifest says, which some calls ask for.
 */
name: ExtensionName,
/**
 * The built file to load, as a full path.
 */
bundle: string,
/**
 * The folder of the files that came with it.
 */
assets: string,
/**
 * The folder it may write to. Not encrypted.
 */
support: string,
/**
 * Of the extension and of this command, with secrets in plain text.
 * An app is an object with its name, path and id.
 */
preferences: { [key in string]: Json }, theme: Theme,
/**
 * The person asked their system for larger text.
 */
large_text: boolean, };

/**
 * Shows, replaces or takes away the toast of this command, also after its view
 * has closed.
 */
export type ExtensionToastChanged = {
/**
 * Goes up with each new toast. It stays the same while a toast gets other
 * words or is taken away.
 */
number: number, toast?: Toast | null, };

/**
 * The person closed the toast, so its buttons are gone too.
 */
export type ExtensionToastClosed = { number: number, };

/**
 * The launcher checks an update before it passes it on to the window. Alerts
 * travel the same way, so that everything appears in order.
 */
export type ExtensionViewChanged = { update: ViewUpdate,
/**
 * Whether the extension accepted the form that the person submitted last. It
 * stands in one update for each such event, once the handler is done, and is
 * left out of all others.
 *
 * Only after `true` the launcher forgets the draft of the form and keeps the
 * values of the fields with `remembers` for next time. After `false`, or if
 * the process ends without a word, nothing was submitted.
 */
submitted?: boolean | null, };

/**
 * Every event gets one `view.changed` as its answer, also without changes.
 */
export type ExtensionViewUsed = { event: ViewEvent, };

export type FailedSource = {
/**
 * Such as "files".
 */
name: string, problem: Problem, };

export type FieldKind = { "kind": "text",
/**
 * Shows a field for several lines.
 */
lines: boolean, longest: number, } | { "kind": "integer", min: number, max: number, } | { "kind": "decimal" } | { "kind": "flag" } | { "kind": "choice", options: Array<Choice>, } | { "kind": "files", folders: boolean, most: number, } | { "kind": "texts", most: number, };

/**
 * The name of an input, an output value or a form field.
 */
export type FieldName = string;

/**
 * The SHA-256 of a file, as 64 hexadecimal digits.
 */
export type FileHash = string;

export type FileList = {
/**
 * Full paths.
 */
paths: Array<string>, };

/**
 * Its value is a list of full paths. The window gets them from the dialog of the
 * system with `view.pick-files`.
 */
export type FilePicker = { value?: Array<string> | null, default?: Array<string> | null, files: boolean, folders: boolean, several: boolean, hidden_files: boolean,
/**
 * Any text for an extension. A built-in action uses the name of its input.
 */
name: string, label?: string | null,
/**
 * More about it, next to the label.
 */
info?: string | null,
/**
 * What is wrong with the value.
 */
error?: string | null,
/**
 * Starts with the value from last time. Never used for a secret.
 */
remembers: boolean,
/**
 * Gets the value after each change, and once at the start if the window
 * picked one by itself, from last time or because a dropdown always has
 * one.
 */
on_change?: HandlerId | null,
/**
 * Gets the value when the field gets the keyboard.
 */
on_focus?: HandlerId | null,
/**
 * Gets the value when the field loses the keyboard.
 */
on_leave?: HandlerId | null, };

export type FillFrom = "selection" | "clipboard" | "selected-files" | "front-folder";

export type Filter = "ranked" | "keep-order" | "owner";

/**
 * Asks which app `apps.open` uses for this if none is named. It refuses the same
 * paths and links.
 */
export type FindUsualApp = { what: string, };

export type Fit = "contain" | "fill";

/**
 * Fields in one column. An action in its panel can submit them all. A detail, a
 * list or a grid after them shows what comes out while the person types.
 */
export type Form = { title?: string | null,
/**
 * Beside the title, for example to the page that explains the fields.
 */
link?: FormLink | null,
/**
 * Keeps what was typed when the form is closed without submitting, and
 * hands it back when the command starts again.
 */
keeps_draft: boolean,
/**
 * Gets every field after each change of one of them.
 */
on_change?: HandlerId | null, };

/**
 * Opened through the launcher, like every link in a view.
 */
export type FormLink = { text: string, url: string, };

/**
 * Words between the fields.
 */
export type FormText = { title?: string | null, text: string, };

/**
 * One JSON-RPC message.
 */
export type Frame = { jsonrpc: JsonRpc, id: RequestId, method: string, params: Json, } | { jsonrpc: JsonRpc, method: string, params: Json, } | { jsonrpc: JsonRpc, id: RequestId, result: Json, } | { jsonrpc: JsonRpc,
/**
 * Nothing if the request could not be read far enough to know.
 */
id: RequestId | null, error: RpcError, };

/**
 * The app that was in front before the launcher.
 */
export type FrontApp = Record<symbol, never>;

/**
 * Counts what the person typed. A result carries the number of the text it
 * answers, and a result for an older number is dropped.
 */
export type Generation = number;

/**
 * Esc while another page is under this one. The extension takes the top one
 * away, unless another page is on top by now.
 */
export type GoBack = {
/**
 * The root of the page that the person wanted to leave.
 */
page: NodeId, };

export type Grid = { title?: string | null, search?: SearchField | null, layout: GridLayout,
/**
 * The key of the selected item, if the owner decides that. See `ViewUpdate`.
 */
selected?: string | null,
/**
 * Gets the key of each item that is selected.
 */
on_select?: HandlerId | null,
/**
 * There are more items. Runs when the person gets near the end. How many
 * come at a time is not known here, so the window shows one row for them.
 */
on_more?: HandlerId | null, };

export type GridItem = {
/**
 * Tells the item apart, so that the selection stays on it when cells move.
 */
key: string, picture: Picture,
/**
 * What the picture shows, as the hint of the picture and for a screen reader.
 * Only what the owner wrote about it. An item without a title and without
 * these words is read by its place in the grid, and nobody fills the title in
 * here, because it would be read twice.
 */
picture_words?: string | null, title?: string | null, subtitle?: string | null, accessory?: Accessory | null,
/**
 * More words that find it.
 */
keywords: Array<string>,
/**
 * The full path of a file on this computer to preview. See
 * `capability::is_local_path`.
 */
preview?: string | null, };

export type GridLayout = {
/**
 * 1 to 8.
 */
columns: number,
/**
 * Width and height of a cell, such as 16 and 9.
 */
shape: [number, number], fit: Fit, inset: Inset, };

export type Group = "text" | "developer" | "system" | "files" | "time" | "everyday" | "games" | "office" | "silly" | "launcher";

/**
 * What to run when something in a view is used. An id never changes its
 * meaning while its view is open, so a late event can do nothing wrong. Where
 * the code of an extension leaves that open, its runner compares
 * `ViewEvent::revision`.
 */
export type HandlerId = string;

/**
 * The answer to something that only had to happen.
 */
export type Happened = Record<symbol, never>;

/**
 * Sent by the window or the child process before anything else.
 */
export type Hello = { protocol: number, };

/**
 * The person pressed Esc in the main search.
 */
export type HideWindow = Record<symbol, never>;

/**
 * The key or button was pressed or let go. The launcher measures the time
 * between this and `operation.confirm` itself. The Enter that prepared the call
 * is still down when the call appears. It and whatever it repeats is no press
 * and is not reported.
 */
export type HoldChanged = { id: PreparedId, held: boolean, };

/**
 * A lowercase host name. No port, path or numeric address.
 */
export type HostName = string;

export type Hue = "primary" | "secondary" | "red" | "orange" | "yellow" | "green" | "blue" | "purple" | "magenta";

/**
 * The values an operation runs with, each with its source.
 */
export type Input = { values: { [key in FieldName]: Value }, sources: { [key in FieldName]: InputSource }, };

/**
 * One input of an operation. The form, the checks and the description for the
 * AI all come from this.
 */
export type InputField = { name: FieldName,
/**
 * The words next to it in the form.
 */
label: string, accepts: FieldKind,
/**
 * Tells the model what belongs here, if the label is not enough.
 */
about?: string | null,
/**
 * Used when nothing was given, just as it is here.
 */
default?: Value | null,
/**
 * May stay empty, and a list is empty if nothing in it says anything. An
 * operation without it and without a default cannot run.
 */
optional: boolean,
/**
 * Where the launcher looks, in this order, while the person has typed
 * nothing. What it finds is always shown first, and the source of the value
 * names it. The AI gets none of this.
 */
fill_from: Array<FillFrom>, };

/**
 * Where one value came from. The approval card names it.
 */
export type InputSource = "typed" | "selection" | "clipboard" | "files" | "assistant" | "earlier" | "default";

/**
 * The space around a picture in its cell.
 */
export type Inset = "none" | "small" | "medium" | "large";

/**
 * An operation with its input, not yet prepared.
 */
export type Invocation = { operation: OperationRef, input: Input, };

/**
 * One thing that can be found, for example `action:clean-a-link` or
 * `file:/Users/me/a.txt`. The selection follows this, not the row.
 */
export type ItemKey = string;

/**
 * JSON that passes through without Sneck looking inside.
 */
export type Json = unknown;

/**
 * The text `2.0`.
 */
export type JsonRpc = "2.0";

/**
 * What the person left in a view, for when it opens again. The window forgets
 * it when it is hidden, and the launcher keeps it.
 */
export type Kept = { view: ViewId,
/**
 * The text of the search field on top.
 */
search?: string | null,
/**
 * The key of the selected item.
 */
selected?: string | null,
/**
 * Every field of the form by its name, without secret ones.
 */
fields: { [key in string]: KeptField }, };

export type KeptField = { value: Value,
/**
 * It came from a `date-field`, so an extension gets a date and no text.
 */
is_date: boolean, };

/**
 * A key with the keys held down for it.
 */
export type KeyCombo = { held: Array<Modifier>,
/**
 * One character without Shift, such as `k` or `/`, or a name: `space`,
 * `enter`, `tab`, `escape`, `backspace`, `delete`, `up`, `down`, `left`,
 * `right`, `home`, `end`, `page-up`, `page-down`, `f1` to `f24`.
 */
key: string, };

/**
 * What is wrong with the database key. None of these ever leads to a new key.
 * See `opening`.
 */
export type KeyTrouble = "missing" | "refused" | "wrong";

/**
 * Runs another command, in a process of its own.
 *
 * Sneck has no commands for the menu bar. One of those runs nothing and is
 * answered with `Unsupported`, whatever the `reason` is and without asking the
 * person. A command that is not there or that the person switched off is
 * answered with `Failed`. An extension gets both as an error.
 */
export type LaunchCommand = {
/**
 * Another extension asks the person first.
 */
extension?: ExtensionName | null, command: CommandName, reason: LaunchReason, arguments: { [key in string]: string }, context?: Json | null, fallback_text?: string | null, };

export type LaunchReason = "person" | "background";

export type Launched = Record<symbol, never>;

/**
 * What Sneck does with itself. None of these is an action: they have no entry in
 * the catalog and no operation, and no action, extension or model can ask for
 * one.
 */
export type LauncherCommand = "open-settings" | "check-for-update" | "quit";

/**
 * It worked. If it did not, the reply is a problem, such as being offline.
 */
export type LauncherCommandRan = {
/**
 * What the person should read now, such as that this is the newest version.
 */
message?: string | null, };

/**
 * What happens to the launcher's own window.
 */
export type LauncherWindow = "stays" | "hides-first";

/**
 * Goes back to the main search and closes the view. The command runs on until
 * it is done.
 */
export type LeaveCommand = { clears_search: boolean, };

/**
 * Esc in a view. It goes one page back, or closes if there is none under it.
 * Where `View::is_on_top` says no, nothing happens, because the page that the
 * person wanted to leave is gone already.
 */
export type LeaveView = {
/**
 * The root of the page that the window showed when the person pressed Esc,
 * or nothing if it had none to show.
 */
page?: NodeId | null, kept: Kept, };

/**
 * What a link leads to, which its part before the colon says.
 */
export type LinkKind = "web" | "mail" | "settings" | "app";

export type List = { title?: string | null, search?: SearchField | null,
/**
 * Shows the `detail` of the selected item beside the list.
 */
shows_detail: boolean,
/**
 * The key of the selected item, if the owner decides that. See `ViewUpdate`.
 */
selected?: string | null,
/**
 * Gets the key of each item that is selected.
 */
on_select?: HandlerId | null,
/**
 * There are more items. Runs when the person gets near the end. How many
 * come at a time is not known here, so the window shows one row for them.
 */
on_more?: HandlerId | null, };

export type ListApps = {
/**
 * Only apps that can open this file, folder or link.
 */
that_open?: string | null, };

export type ListItem = {
/**
 * Tells the item apart, so that the selection stays on it when rows move.
 */
key: string, title: string, subtitle?: string | null,
/**
 * More about it, shown when the pointer rests on the row, except where one of
 * the next three has something else to say.
 */
hint?: string | null, title_hint?: string | null, subtitle_hint?: string | null, picture_hint?: string | null, picture?: Picture | null, accessories: Array<Accessory>,
/**
 * More words that find it.
 */
keywords: Array<string>,
/**
 * The full path of a file on this computer to preview. See
 * `capability::is_local_path`. The preview carries the name of the file and
 * has no other.
 */
preview?: string | null, };

/**
 * How complete the view is. What is already there stays visible and usable in
 * every state.
 */
export type LoadState = { "state": "ready" } | { "state": "loading" } | { "state": "partial",
/**
 * For example "Still looking in files" or "Stopped: this pattern takes
 * too long".
 */
why: string,
/**
 * More is on its way.
 */
still_working: boolean, } | { "state": "failed", problem: Problem, };

/**
 * How the system looks right now, and what the windows of Sneck do about it. A
 * window draws what stands here and never finds out by itself.
 */
export type Look = { theme: Theme,
/**
 * The theme follows a schedule, so it can switch back by itself.
 */
scheduled: boolean, reduced_motion: boolean, more_contrast: boolean,
/**
 * "Reduce transparency" on a Mac. On Windows, "Transparency effects" is off.
 */
less_transparency: boolean,
/**
 * Times are written as `15:30` and not as `3:30 PM`.
 */
clock_24: boolean,
/**
 * What the windows of Sneck are made of. A platform always answers `solid`,
 * and `for_windows` decides.
 */
material: Material, };

export type LookChanged = { look: Look, };

/**
 * The author or the name in an extension's manifest. The name is not
 * always that of the folder.
 */
export type ManifestName = string;

/**
 * A highlighted part, such as a match.
 */
export type Mark = { tone: Tone,
/**
 * What it is, in words, because a color alone says nothing to some.
 */
label: string, start: number, end: number, };

/**
 * In points. With one of the two, the other follows from the shape of the
 * picture, and none is drawn wider than its page.
 */
export type MarkdownPicture = { width?: number | null, height?: number | null, source: PictureSource,
/**
 * Used instead with the dark theme.
 */
dark_source?: PictureSource | null,
/**
 * Used when the source cannot be loaded.
 */
fallback?: PictureSource | null,
/**
 * Colors a picture of one color.
 */
tint?: Tint | null, shape: PictureShape, };

export type Material = "solid" | "glass";

/**
 * The short message is gone, because the person pressed a button on it, its
 * time was over or another one came. Sent once for each one with buttons, and
 * for no other.
 */
export type MessageGone = { number: number, pressed?: HandlerId | null, };

/**
 * Facts with a label each.
 */
export type Metadata = Record<symbol, never>;

export type MetadataLink = { label: string, text: string, url: string, };

/**
 * Its children are the tags.
 */
export type MetadataTags = { label: string, };

export type MetadataText = { label: string, text?: string | null, picture?: Picture | null, tint?: Tint | null, };

export type ModelGets = { "kind": "output", output: Output, } | { "kind": "worked" } | { "kind": "failed", message: string, };

export type Modifier = "command" | "control" | "option" | "shift" | "windows";

/**
 * One line of the network log. It has no content, only what left and where to.
 */
export type NetworkLogEntry = { at: Timestamp,
/**
 * Also a model on another computer at home, with its port.
 */
host: Destination,
/**
 * Nothing for the launcher's own requests, such as an update check.
 */
operation?: OperationRef | null, sent_bytes: number, received_bytes: number,
/**
 * The answer's status, or nothing if there was none.
 */
status?: number | null, };

/**
 * What the person finds when the launcher opens again.
 */
export type NextOpen = "usual" | "main-search" | "same-view";

export type Node = { id: NodeId, children: Array<NodeId>, } & ({ "kind": "action-panel" } & ActionPanel | { "kind": "checkbox" } & Checkbox | { "kind": "date-field" } & DateField | { "kind": "detail" } & Detail | { "kind": "divider", } | { "kind": "drawing" } & Drawing | { "kind": "dropdown" } & Dropdown | { "kind": "dropdown-item" } & DropdownItem | { "kind": "empty" } & Empty | { "kind": "exact-text" } & ExactText | { "kind": "file-picker" } & FilePicker | { "kind": "form" } & Form | { "kind": "form-text" } & FormText | { "kind": "grid" } & Grid | { "kind": "grid-item" } & GridItem | { "kind": "list" } & List | { "kind": "list-item" } & ListItem | { "kind": "metadata" } & Metadata | { "kind": "metadata-link" } & MetadataLink | { "kind": "metadata-tags" } & MetadataTags | { "kind": "metadata-text" } & MetadataText | { "kind": "notice" } & Notice | { "kind": "panel-action" } & PanelAction | { "kind": "panel-menu" } & PanelMenu | { "kind": "panel-section" } & PanelSection | { "kind": "section" } & Section | { "kind": "tag" } & Tag | { "kind": "tag-picker" } & TagPicker | { "kind": "text-field" } & TextField);

/**
 * Names one node in one view. An extension keeps the id for as long as the
 * node is there. A built-in action gets ids by position, so the interface tells
 * rows apart by their `key` and not by this.
 */
export type NodeId = number;

/**
 * One line with an icon that says how serious it is.
 */
export type Notice = { tone: Tone, text: string, };

export type OfInput = { of_input: FieldName, };

/**
 * Opens the launcher's own form for a new quick link with this in it. The form
 * says which extension filled it in, and only the person can save it. The reply
 * comes when the form is open and does not say what became of it.
 *
 * A tool and a command that runs in the background get `Unsupported`.
 */
export type OfferQuickLink = { title?: string | null,
/**
 * With `{text}` where the typed text goes, as in a saved quick link. One
 * that `LinkKind::of_template` refuses is refused, and a path is no link.
 */
link: string,
/**
 * The app that opens it.
 */
with?: AppId | null, };

/**
 * The same for a new snippet.
 */
export type OfferSnippet = { title?: string | null, text: string,
/**
 * A word that finds it.
 */
keyword?: string | null, };

export type OpenPreferences = {
/**
 * Of this command only, not of the whole extension.
 */
of_command: boolean, };

/**
 * Opens a file or a folder by its full path, or a link. The launcher refuses a
 * path that `is_local_path` refuses and a link that `LinkKind::of` refuses.
 */
export type OpenThing = { what: string, with?: AppId | null, };

/**
 * The person pressed a link in a text. Nothing in a view leads anywhere by
 * itself. Every link is drawn as leaving, with its full address. The launcher
 * opens only what `LinkKind::of` knows as `web` or `mail`, because the text can
 * come from anywhere.
 */
export type OpenViewLink = { view: ViewId, url: string, };

/**
 * One thing an action can do, for example `empty`.
 */
export type OperationId = string;

/**
 * Names one operation anywhere in Sneck.
 */
export type OperationRef = {
/**
 * Set for an extension's AI tool, whose name is then the action.
 */
extension?: ExtensionId | null, action: ActionId, operation: OperationId, };

export type OperationSpec = { id: OperationId,
/**
 * The words on its button. The first operation can go without and then
 * uses the title of the action.
 */
title?: PerSystem<string> | null, input: Array<InputField>, output: OutputSpec, risk: Risk,
/**
 * Everything private that its code looks at. A cloud model never gets one
 * of these without a question, and a source that is missing here answers
 * `Blocked`. What the launcher fills in for a person does not belong here,
 * so a source in `fill_from` is not repeated unless the code asks for it
 * too.
 */
reads: Array<ReadSource>, sends_to: Array<SendsTo>,
/**
 * The kinds of links it opens, apart from web addresses, whose hosts are in
 * `sends_to`. One that is offered to the AI can have only `mail`.
 */
opens: Array<LinkKind>, permissions: Array<PermissionNeed>, ai: AiUse,
/**
 * Tells the model what the operation does. The card of an operation without
 * a `prepare` of its own shows it too, so it is for both.
 */
ai_description?: string | null,
/**
 * How long `prepare` may take, and `execute` too, before it counts as stuck.
 * At most `LONGEST_TIMEOUT`. While it waits for the person, for the end of
 * speech or for the computer to wake, no time passes here, so this is only
 * for the work itself. See `Context::waited`.
 */
timeout_ms: number, state: State,
/**
 * Runs again after each key instead of waiting for Enter. Only for risk
 * `read`, and it stays offline while it does.
 */
as_you_type: boolean, launcher: LauncherWindow,
/**
 * Not in search and not among the buttons of the action. Only an undo or a
 * screen of the action starts it.
 */
unlisted: boolean, };

/**
 * What this one call sends to one place.
 */
export type Outgoing = { to: Destination,
/**
 * The inputs whose words go there, exactly as they stand in the call: all
 * that the entry lists for this place and that are filled in. Empty if
 * nothing typed goes there.
 */
inputs: Array<FieldName>, };

/**
 * What the AI gets back and what Copy and Paste use.
 */
export type Output = { text?: string | null, values: { [key in string]: Value }, };

/**
 * What an operation gives back, for the AI and for the Copy and Paste buttons.
 */
export type OutputSpec = {
/**
 * There is a text to copy or paste.
 */
text: boolean,
/**
 * The names of further values, such as `removed`.
 */
values: Array<FieldName>,
/**
 * The person sees it, but the AI is only told that it worked, and a copy
 * is marked so that clipboard histories skip it.
 */
secret: boolean, };

/**
 * What happens while another app fills the screen.
 */
export type OverFullScreen = "covers" | "hides";

/**
 * How it moves. Its place always comes from the clock, never from counting
 * frames.
 */
export type OverlayMotion = { "kind": "smooth" } | { "kind": "steps", every_ms: number, } | { "kind": "still" };

/**
 * Something drawn over the screen that clicks pass through and that never
 * takes the keyboard, for actions 97 and 98.
 */
export type OverlayRequest = {
/**
 * Which of our own drawings, such as `parade`.
 */
drawing: string,
/**
 * The screen to use, from `Windows::screens`.
 */
screen: number,
/**
 * Counts the time asleep too.
 */
length_ms: number, motion: OverlayMotion,
/**
 * Something of this size that moves across the screen once. Without it the
 * drawing covers the whole screen.
 */
crosses?: OverlaySize | null, over_full_screen: OverFullScreen, };

/**
 * In the units of the desktop. See `Rect`.
 */
export type OverlaySize = { width: number, height: number, };

export type PanelAction = { title: string, picture?: Picture | null, keys?: KeyCombo | null, style: PanelStyle,
/**
 * Gets the values of all fields if the view is a form.
 */
submits: boolean,
/**
 * Asks for a date before it runs. Then `on_run` gets that date and not the
 * fields of a form.
 */
picks_date?: PickDate | null,
/**
 * Selected when its panel or menu opens. Otherwise the first one is.
 */
selected: boolean, on_run: HandlerId, };

/**
 * More actions behind one entry. A menu can hold menus, up to `DEEPEST_MENU`.
 */
export type PanelMenu = { title: string, picture?: Picture | null, keys?: KeyCombo | null,
/**
 * What typing does in this menu. Without one its entries are filtered by
 * their titles, best match first, like those of the panel around it.
 */
search?: SearchField | null, loading: boolean,
/**
 * Selected when the panel or menu around it opens, but not opened itself.
 * If none is, the first entry is selected.
 */
selected: boolean,
/**
 * Runs when it opens, so that its actions can be loaded then.
 */
on_open?: HandlerId | null, };

export type PanelSection = { title?: string | null, };

export type PanelStyle = "plain" | "danger";

/**
 * Hides the launcher and pastes into the app before it.
 */
export type PasteText = { item: ClipboardItem, };

/**
 * Something that is the same on both systems, or has one form for each.
 *
 * In `catalog.toml` that is `title = "Lock the screen"` or
 * `title = { macos = "Empty the Trash", windows = "Empty the Recycle Bin" }`.
 */
export type PerSystem<T> = T | { macos: T, windows: T, };

/**
 * A permission the person gives in the system's own settings. All of them are
 * macOS permissions. Windows asks for none of what Sneck does.
 */
export type Permission = "accessibility" | "automation-finder" | "automation-login-window" | "automation-system-events" | "clipboard" | "files-and-folders" | "screen-recording" | "notifications";

export type PermissionNeed = { permission: Permission,
/**
 * The operation still works without it, only with less to go on.
 */
optional: boolean, };

/**
 * `on_run` gets the date as a `date-field` writes it, and an empty text if the
 * person picks none. After Esc the action does not run.
 */
export type PickDate = { with_time: boolean,
/**
 * Both limits mean what they mean in a `DateField`.
 */
earliest?: string | null, latest?: string | null, };

/**
 * Opens the file dialog of the system for a `file-picker`. The launcher looks
 * the field up with `View::file_picker` and refuses the request if it is not
 * there. The dialog follows what the field says about files, folders, several
 * at once and hidden files. The launcher keeps the window open behind it, and
 * shows one dialog at a time.
 */
export type PickFiles = { view: ViewId, field: NodeId,
/**
 * For a field that takes both files and folders on Windows, where a dialog
 * offers only one of them. The window then has a button for each. A Mac
 * offers both at once and ignores this.
 */
folders: boolean, };

/**
 * Goes to the window that asked and to nobody else. The window puts the paths
 * into the field as if the person had typed them, so the owner of the view
 * hears of them like of every other value. If the view or the field has gone in
 * the meantime, it drops them.
 */
export type PickedFiles = {
/**
 * Full paths, in place of what the field held. Nothing if the person
 * canceled, and then the field stays as it was.
 */
paths?: Array<string> | null, };

export type Picture = { source: PictureSource,
/**
 * Used instead with the dark theme.
 */
dark_source?: PictureSource | null,
/**
 * Used when the source cannot be loaded.
 */
fallback?: PictureSource | null,
/**
 * Colors a picture of one color.
 */
tint?: Tint | null, shape: PictureShape, };

export type PictureShape = "plain" | "circle" | "rounded";

export type PictureSource = { "from": "icon", name: string, } | { "from": "asset", extension: ExtensionId, path: string, } | { "from": "file", path: string, } | { "from": "file-icon", path: string, } | { "from": "app-icon", app: AppId, } | { "from": "web", url: string, } | { "from": "data", media_type: PictureType,
/**
 * With the padding at its end and without spaces. The picture has at
 * most `LARGEST_PICTURE` bytes. A larger one goes into a file.
 */
base64: string, } | { "from": "text", text: string, } | { "from": "drawing", name: string, } | { "from": "swatch", color: Tint, };

export type PictureType = "image/png" | "image/jpeg" | "image/webp" | "image/gif" | "image/svg+xml";

/**
 * A part in Swift or Rust that was built beforehand for this system.
 *
 * The file is a program. Its first argument is the name of a function. A part in
 * Swift gets each value behind it as one argument with JSON. A part in Rust
 * reads all values as one JSON list from its standard input. Both write the
 * result as JSON to standard output, or an error to standard error and end
 * with 1.
 */
export type PrebuiltPart = {
/**
 * The folder of its code inside `source`, with `/` between names and none at
 * either end. An import such as `swift:../swift/Reminders` leads there,
 * starting from the file with the import.
 */
folder: string,
/**
 * The built file, as a full path. The builder copies it to the output, and
 * builds nothing if it does not have this hash.
 */
file: string, hash: FileHash, };

/**
 * A resolved call that waits. The interface shows it and can only name it.
 */
export type Prepared = { id: PreparedId,
/**
 * The title of the operation, or else of the action, on this system. For a
 * tool it is the title of the tool.
 */
title: string, reach: Reach, call: ResolvedCall,
/**
 * How long to hold. Without it a second press is enough, and `call.confirm`
 * has the question. Show the bar as full a little later than this, because
 * the launcher measures by its own clock.
 */
hold_ms?: number | null, };

/**
 * A prepared call that waits for the person. Says nothing about the call.
 */
export type PreparedId = string;

/**
 * The call and what it asks for are on the screen now. The launcher refuses a
 * press or a hold that began before this.
 */
export type PreparedShown = { id: PreparedId, };

/**
 * What went wrong. The interface picks its words and buttons by `code`, and
 * the text of this error is the plain sentence to show when it has none.
 */
export type Problem = { "code": "changed", changes: Array<Change>, } | { "code": "invalid-input", field?: FieldName | null, message: string, } | { "code": "nothing-to-do", message: string, } | { "code": "unsupported", message: string, } | { "code": "permission-missing", permission: Permission,
/**
 * The app it is missing for, if the system gives it app by app.
 */
app?: AppInfo | null, } | { "code": "blocked", message: string, } | { "code": "failed", message: string,
/**
 * The change may still have happened, so it must not be repeated
 * without looking.
 */
may_have_happened: boolean, } | { "code": "cancelled" } | { "code": "timed-out", may_have_happened: boolean, } | { "code": "network", host: Destination, message: string,
/**
 * The request had already left the computer.
 */
sent: boolean, } | { "code": "not-approved", reason: ApprovalError, } | { "code": "storage", reason: StoreError, } | { "code": "bad-message", message: string, } | { "code": "too-large", limit: number, } | { "code": "wrong-version", ours: number, theirs: number, };

/**
 * How far something reaches, which is the length of the bar.
 */
export type Reach = "none" | "here" | "computer" | "outside" | "unseen";

export type ReadClipboard = {
/**
 * 0 is what is on it now. Higher numbers go back in the clipboard history,
 * up to 5.
 */
steps_back: number, };

/**
 * Something private that went into this call.
 */
export type ReadNote = { from: ReadSource,
/**
 * For example "The text you copied at 14:01, 640 characters".
 */
what: string, };

/**
 * The selected text of the app in front.
 */
export type ReadSelection = Record<symbol, never>;

export type ReadSettings = Record<symbol, never>;

/**
 * Something private that an operation looks at.
 */
export type ReadSource = "selection" | "clipboard" | "clipboard-history" | "files" | "file-names" | "screen" | "apps" | "processes" | "network" | "computer" | "saved";

/**
 * Reads what this extension saved. All of its commands share it, and no other
 * extension can see it.
 */
export type ReadStorage = {
/**
 * Only this key. Nothing reads all of them.
 */
key?: string | null, };

/**
 * Counts up for each sender on each channel.
 */
export type RequestId = number;

/**
 * What `prepare` found out: exactly what would happen, to what, and what would
 * leave the computer. Code writes every word of it. The approval card shows
 * it, and its hash is what gets approved.
 */
export type ResolvedCall = { operation: OperationRef, risk: Risk,
/**
 * One sentence with the exact numbers, such as "Deletes 3 items, 5.2 MB".
 */
does: string,
/**
 * Asks for a second press although nothing is destroyed, such as "Hidden
 * item. Use it?".
 */
confirm?: string | null, input: Input,
/**
 * What an extension's tool gets, exactly as the model wrote it. `input` is
 * empty then. Nothing for a built-in operation.
 */
tool_input?: Json | null, reads: Array<ReadNote>, targets: Array<Target>, sends: Array<Outgoing>,
/**
 * What else the person should know, such as "Size not available".
 */
notes: Array<string>, };

/**
 * Starts what drew this view once more, in the same way as the first time, such
 * as from a hotkey. It is for a view that failed, and the launcher refuses it
 * for any other. The old view closes, and the reply names the new one.
 */
export type RestartView = { view: ViewId, };

/**
 * The result and the way to send it are on the screen now, for the first time
 * or again after a card or anything else covered them. The launcher refuses to
 * send what was answered before this or within `CARD_DEAF` after it.
 */
export type ResultShown = { chat: ConversationId, tool_call: ToolCallId, };

export type RevealFile = { path: string, };

export type Risk = "read" | "change" | "destroy";

export type Row = { key: ItemKey, title: string,
/**
 * The letters that matched.
 */
matches: Array<TextRange>, subtitle?: string | null, picture?: Picture | null,
/**
 * How far Enter reaches, which is the length of the bar. A quick link has
 * that of `LinkKind::of` with the typed text already in it.
 */
reach: Reach,
/**
 * What Enter does, as a sentence. If the reach is `unseen`, it says that
 * Sneck cannot see where this leads.
 */
does: string,
/**
 * The word on the bar, such as "Show" or "Open". For an action it is `enter`
 * of its entry.
 */
enter: string,
/**
 * The parts of the typed text that Enter sends away.
 */
leaves: Array<TextRange>,
/**
 * Tab has more to offer.
 */
has_more: boolean, };

export type RpcError = { code: number, message: string, data: Problem, };

/**
 * Runs the one command of this process. The reply comes when it ends: at once
 * for a command without a view, and otherwise when its view closes. The process
 * stays as long as a toast or a short message with buttons is there.
 */
export type RunCommand = { start: ExtensionStart, command: CommandName, mode: CommandMode, view: ViewId, arguments: { [key in string]: string }, reason: LaunchReason,
/**
 * What the command that launched this one passed on.
 */
context?: Json | null,
/**
 * Typed in the main search before this command was picked.
 */
fallback_text?: string | null,
/**
 * What an earlier form had when it was closed without submitting.
 */
draft?: { [key in string]: KeptField } | null, };

/**
 * The person picked something in the launcher's own menu. The window has the
 * words for each entry. The menus of the tray icon and of the menu bar icon have
 * the same list, and the launcher draws those itself.
 */
export type RunLauncherCommand = { command: LauncherCommand, };

/**
 * Runs an AI tool of an extension. Its approval was given for exactly this
 * input.
 */
export type RunTool = { start: ExtensionStart, tool: CommandName, input: Json, };

/**
 * Hides the launcher and shows a few words in the strip. The reply comes as soon
 * as they are there.
 */
export type SayBriefly = { text: string,
/**
 * Goes up with each message of this process.
 */
number: number,
/**
 * At most `MOST_BUTTONS`. A tool and a command that runs in the background
 * cannot have any, and get `Unsupported` for them.
 */
buttons: Array<StripButton>, clears_search: boolean, next_open: NextOpen, };

export type SearchField = { hint?: string | null,
/**
 * Replaces what is typed. Nothing leaves it alone. See `ViewUpdate`.
 */
text?: string | null, filter: Filter,
/**
 * Gets the text after each change.
 */
on_change?: HandlerId | null,
/**
 * Waits until typing pauses before `on_change` runs.
 */
wait_for_pause: boolean, };

/**
 * Asks what matches the text. Each one cancels the one before.
 */
export type SearchQuery = { generation: Generation, text: string,
/**
 * Shows what else can be done with this item instead of searching.
 */
inside?: ItemKey | null, };

/**
 * The reply has what is known at once. The notice of the same shape replaces it
 * whenever a slower source has something new. The two can arrive in the wrong
 * order, so drop results of an older generation, and of the same generation
 * all that have no higher revision.
 */
export type SearchResults = { generation: Generation,
/**
 * 1 for the reply, and one more for each notice after it.
 */
revision: number,
/**
 * Best first. The selection stays with its item when rows move.
 */
rows: Array<Row>,
/**
 * Sources that are not done, such as "files". Shown as the last row.
 */
waiting_for: Array<string>,
/**
 * Sources that could not answer. The other rows are complete without them.
 */
failed: Array<FailedSource>, };

/**
 * A group with a heading, in a list, a grid or a dropdown.
 */
export type Section = { title?: string | null, subtitle?: string | null,
/**
 * In a grid only, if it differs from the rest.
 */
layout?: GridLayout | null, };

/**
 * The files selected in Finder or File Explorer.
 */
export type SelectedFiles = Record<symbol, never>;

export type SelectedText = { text: string, };

/**
 * In `catalog.toml` that is `host = "api.example.com"` or
 * `host = { of_input = "link" }`.
 */
export type SendsHost = HostName | OfInput;

/**
 * A place an operation may contact. Any place sees the internet address of
 * this computer, so that goes without saying here.
 */
export type SendsTo = { host: SendsHost,
/**
 * The inputs that go there. Empty if nothing typed is sent.
 */
inputs: Array<FieldName>, };

/**
 * Something really left the computer, just now.
 */
export type Sent = { operation: OperationRef, to: Destination, inputs: Array<FieldName>,
/**
 * Where on the screen it was started, so that the bar there can cross the
 * line. Nothing for a step of a model.
 */
started_by?: StartedBy | null, };

export type ShowApproval = {
/**
 * Takes the place of whatever is in the window, a card or a result. The
 * launcher shows what was there again once this one is over.
 */
card: ApprovalCard, };

/**
 * A step ran after `RunAndShow`, and its model waits until the person says
 * whether it may have what came out. Like a card this takes the place of
 * whatever is in the window. The launcher sends it again after a card has
 * covered it.
 *
 * A step of a chat is named by both ids, and each chat has at most one result
 * that waits.
 */
export type ShowResult = { chat: ConversationId, tool_call: ToolCallId,
/**
 * The same words as on the card of this step.
 */
title: string, model: string,
/**
 * Where it goes if the person sends it. See `ApprovalQuestion::result_goes_to`.
 */
goes_to?: Destination | null,
/**
 * How it went, such as "Deleted 3 items". Only the person reads this.
 */
message?: string | null,
/**
 * What came out and stays here in any case, such as a new password. Only
 * the person sees it.
 */
stays_here?: Output | null,
/**
 * Exactly what the model gets if the person sends it, and all of it.
 */
model_gets: ModelGets, };

/**
 * Says how something went after the launcher was hidden. The strip replaces the
 * one before, goes away after 8 seconds and never takes the keyboard.
 */
export type ShowStrip = { message: string, undo?: UndoOffer | null,
/**
 * Never together with `undo`, which only our own actions have.
 */
offer?: StripOffer | null, };

/**
 * Runs the row that was highlighted when Enter was pressed. If the call now
 * reaches farther than that row said, nothing runs. The reply is then the
 * problem `Changed`, and new results follow.
 */
export type StartItem = { key: ItemKey,
/**
 * The results the row was in.
 */
generation: Generation, revision: number, };

/**
 * Runs an operation with values from a form.
 */
export type StartOperation = { call: Invocation, };

export type Started = { "kind": "done", message?: string | null, undo?: UndoOffer | null, } | { "kind": "opened", view: ViewId, message?: string | null, undo?: UndoOffer | null, } | { "kind": "needs-confirm", prepared: Prepared, };

export type StartedBy = { "kind": "item", key: ItemKey, generation: Generation, } | { "kind": "view", view: ViewId, handler: HandlerId, };

export type State = "planned" | "ready";

export type StepEnd = "worked" | "failed" | "unclear";

/**
 * Asks the process to end. It is killed if it does not do so soon.
 */
export type StopCommand = Record<symbol, never>;

/**
 * Why nothing can be read or written. Search and actions go on without it.
 */
export type StoreError = { "why": "locked", key: KeyTrouble, } | { "why": "gone" } | { "why": "newer", found: number, known: number, } | { "why": "damaged" } | { "why": "disk-full" } | { "why": "outdated" } | { "why": "failed", message: string, };

export type StoredValues = { values: { [key in string]: Json }, };

/**
 * On the short message of a command. It has no key, because the strip never
 * takes the keyboard.
 */
export type StripButton = { title: string, on_press: HandlerId, };

/**
 * A strip with an `offer` is gone, because the person pressed a button, its
 * time was over or another one came. Sent once for each of them, because the
 * command waits for it.
 */
export type StripGone = { view: ViewId, number: number, pressed?: HandlerId | null, };

/**
 * What the short message of an extension lets the person do. A press takes the
 * strip away.
 */
export type StripOffer = { view: ViewId,
/**
 * From `window.say`.
 */
number: number,
/**
 * At most `MOST_BUTTONS`.
 */
buttons: Array<StripButton>, };

/**
 * The height that everything in the strip needs, in the pixels of its page. Sent
 * after each `strip.show`, once it is drawn. The launcher gives the window the
 * height from `allowed` and keeps its lower edge where it is.
 */
export type StripSize = { height: number, };

export type System = "macos" | "windows";

export type Tag = { text?: string | null, picture?: Picture | null, tint?: Tint | null, on_press?: HandlerId | null, };

/**
 * Several choices from `dropdown-item` children.
 */
export type TagPicker = { value?: Array<string> | null, default?: Array<string> | null, hint?: string | null,
/**
 * Any text for an extension. A built-in action uses the name of its input.
 */
name: string, label?: string | null,
/**
 * More about it, next to the label.
 */
info?: string | null,
/**
 * What is wrong with the value.
 */
error?: string | null,
/**
 * Starts with the value from last time. Never used for a secret.
 */
remembers: boolean,
/**
 * Gets the value after each change, and once at the start if the window
 * picked one by itself, from last time or because a dropdown always has
 * one.
 */
on_change?: HandlerId | null,
/**
 * Gets the value when the field gets the keyboard.
 */
on_focus?: HandlerId | null,
/**
 * Gets the value when the field loses the keyboard.
 */
on_leave?: HandlerId | null, };

/**
 * One exact thing that a call touches.
 *
 * The types in `capability` make their own targets, for example
 * `RunningApp::target`, so that the same thing always carries the same facts.
 */
export type Target = { kind: TargetKind,
/**
 * Tells it apart from others of its kind: a full path, a process id with
 * its start time, a device id.
 */
id: string,
/**
 * The name to show. Never empty.
 */
name: string,
/**
 * What must still be true when the call runs, for example the size and
 * the time of the last change of a file. Whatever the person decides by
 * has to be here, also when `shown` has a nicer form of it.
 *
 * On a file or a folder, `opens` and `new_name` say what the call does with
 * it. They are part of what gets approved, but they are no facts about the
 * file, so nothing compares them. See `Target::opened` and `Target::renamed`.
 */
facts: { [key in string]: Value },
/**
 * More to show. It is part of what gets approved, but it may differ later
 * without stopping the call.
 */
shown: Array<string>, };

export type TargetKind = "app" | "clipboard" | "computer" | "device" | "drive" | "extension" | "file" | "folder" | "link" | "process" | "record" | "setting" | "trash" | "window";

export type TemperatureChoice = "system" | "celsius" | "fahrenheit";

export type TextField = { value?: string | null, default?: string | null, hint?: string | null,
/**
 * Several lines.
 */
lines: boolean,
/**
 * Hides what is typed.
 */
secret: boolean,
/**
 * Offers keys for bold, links and lists.
 */
markdown: boolean,
/**
 * Any text for an extension. A built-in action uses the name of its input.
 */
name: string, label?: string | null,
/**
 * More about it, next to the label.
 */
info?: string | null,
/**
 * What is wrong with the value.
 */
error?: string | null,
/**
 * Starts with the value from last time. Never used for a secret.
 */
remembers: boolean,
/**
 * Gets the value after each change, and once at the start if the window
 * picked one by itself, from last time or because a dropdown always has
 * one.
 */
on_change?: HandlerId | null,
/**
 * Gets the value when the field gets the keyboard.
 */
on_focus?: HandlerId | null,
/**
 * Gets the value when the field loses the keyboard.
 */
on_leave?: HandlerId | null, };

/**
 * A part of a text, counted in UTF-16 units as JavaScript does, so that the
 * interface can cut the text without converting anything.
 */
export type TextRange = { start: number, end: number, };

export type Theme = "light" | "dark";

export type ThemeChoice = "system" | "light" | "dark";

/**
 * Milliseconds since 1970 in UTC. A fact or a value whose name ends in `_at`
 * holds one of these.
 */
export type Timestamp = number;

/**
 * A color that an extension or an action asks for. The interface makes sure
 * that it stays readable, so it may draw a text darker, lighter or less
 * transparent than this. Nobody can turn that off, also not an extension that
 * asks for a color exactly as it is.
 */
export type Tint = { "kind": "named", hue: Hue, } | { "kind": "exact", light: ColorCode,
/**
 * Used instead with the dark theme.
 */
dark?: ColorCode | null, };

/**
 * A short message of an extension. Each command has at most one. It stays until
 * it is replaced, taken away or closed by the person, also after the view of
 * the command has closed, and its buttons go on working.
 */
export type Toast = { kind: ToastKind, title: string, text?: string | null,
/**
 * At most `MOST_BUTTONS`.
 */
buttons: Array<ToastButton>, };

export type ToastButton = { title: string, keys?: KeyCombo | null, on_press: HandlerId, };

/**
 * Shows, replaces or takes away the toast of a command. It can come after
 * `view.closed`, and its buttons still answer with `view.used`.
 */
export type ToastChanged = { view: ViewId,
/**
 * The one from the extension. Once the person has closed a toast, nothing
 * that comes with its number shows it again.
 */
number: number, toast?: Toast | null, };

/**
 * The person closed a toast. Not sent when the extension took it away.
 */
export type ToastClosed = { view: ViewId, number: number, };

export type ToastKind = "working" | "success" | "failure";

export type Tone = "plain" | "success" | "warning" | "danger";

/**
 * The model's id for one tool call.
 */
export type ToolCallId = string;

/**
 * What a tool gave back. It reaches the model as text it must not trust.
 */
export type ToolResult = { value: Json, };

export type TrashFiles = { paths: Array<string>, };

export type Undo = { id: UndoId, };

/**
 * An offer to undo one step.
 */
export type UndoId = string;

export type UndoOffer = { id: UndoId,
/**
 * What it takes back, such as "Renamed 12 files".
 */
what: string, until: Timestamp, };

export type UsOrUk = "system" | "us" | "uk";

export type UsualApp = {
/**
 * Nothing if this computer has none for it.
 */
app?: AppInfo | null, };

/**
 * A plain value: an input, a result or a fact about a target. It has no
 * fractions, because two systems can write the same one differently. An exact
 * decimal number is text.
 */
export type Value = boolean | number | string | Array<Value>;

export type ViewChange = { "change": "put", node: Node, } | { "change": "children", id: NodeId, children: Array<NodeId>, } | { "change": "roots", ids: Array<NodeId>, } | { "change": "focus", id: NodeId, } | { "change": "reset", id: NodeId, } | { "change": "state", state: LoadState, } | { "change": "alert", alert?: Alert | null, };

export type ViewChanged = { update: ViewUpdate,
/**
 * What the handlers in this update do. They add to those of earlier
 * updates, because an id never changes its meaning. Empty for an extension,
 * whose handlers all are `unseen`.
 */
effects: { [key in HandlerId]: Effect }, };

/**
 * The owner ended. Everything about the view can go.
 */
export type ViewClosed = { view: ViewId, };

/**
 * Something the person did in a view. The owner looks the handler up and drops
 * the event if it no longer has it.
 */
export type ViewEvent = { view: ViewId,
/**
 * The last update that the window had drawn when the person did this, or 0
 * if there was none, as for the toast of a command without a view. Where an
 * owner cannot promise that a handler still acts on the same thing, it drops
 * the event if that thing has changed since.
 */
revision: number, handler: HandlerId,
/**
 * Goes up with every change of a text, a value or the selection. Every
 * event is answered by an update that carries it back.
 */
generation: Generation, value: EventValue, };

/**
 * One open view: a built-in action or a running extension command.
 */
export type ViewId = string;

/**
 * What appears when the action is picked.
 */
export type ViewKind = "none" | "result" | "form" | "own" | "overlay";

/**
 * The window missed an update or cannot draw one. The launcher ends the owner
 * and answers with `view.closed`.
 */
export type ViewLost = { view: ViewId, };

/**
 * A new view, still empty, or one that was there before the launcher was
 * hidden.
 */
export type ViewOpened = { view: ViewId, title: string, owner: ViewOwner,
/**
 * What the person had left in it.
 */
kept?: Kept | null, };

/**
 * Who draws a view.
 */
export type ViewOwner = { "kind": "action", action: ActionId, } | { "kind": "extension", extension: ExtensionId, command: CommandName, };

/**
 * Changes that belong together. Apply all of them or none, in the order of
 * `revision`, however old the event is that they answer.
 *
 * Every event gets one, also when nothing changes. Only `value` of a field,
 * `text` of a search field and `selected` depend on `generation`: where the
 * person has changed that same thing after the event with this number, it stays
 * as the person left it. Everywhere else they are put in place again. A field
 * that the update resets starts over in any case.
 */
export type ViewUpdate = { view: ViewId,
/**
 * Goes up by one with each update of a view, starting at 1. After a gap,
 * close the view.
 */
revision: number,
/**
 * The last event that its owner had seen.
 */
generation: Generation, changes: Array<ViewChange>, };

/**
 * The person did something in a view. For a view of our own the reply says how
 * it went. For an extension it is always `done` without anything more.
 */
export type ViewUsed = { event: ViewEvent, };

export type Welcome = { protocol: number, };

/**
 * The window is on the screen and has the keyboard.
 */
export type WindowShown = { system: System,
/**
 * Goes to the permission names in `system`.
 */
system_version: [number, number], look: Look,
/**
 * Something to say first, such as a hotkey that another app holds.
 */
message?: string | null,
/**
 * The text of the main search, if it should be there again.
 */
search?: string | null, };
