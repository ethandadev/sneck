# Interfaces

`crates/contracts` holds the types, traits and checks that every other part is built on. It reads no file, calls no system function and opens no connection. The comments in the code say what each type means. This page says how they fit together and how to add to them.

| Module | What it covers |
|---|---|
| `action` | The registry entry of an action, its input, `prepare`, `execute` and the call between them |
| `approval`, `canonical` | A person's yes to one exact call, and the hash that ties the two together |
| `view` | The tree that built-in actions and extensions both draw |
| `message` | Everything between the launcher, its windows, an extension process and the builder |
| `capability` | One small trait for each thing the system can do |
| `storage`, `settings` | What is kept, where, for how long, and how both formats move forward |
| `clock`, `random`, `outbound` | Time, chance and the internet, so that a test can replace them |
| `problem` | The one error that reaches the person |
| `tokens` | The names of the design tokens. The values are in the interface |
| `names`, `value`, `system`, `task` | Checked ids, plain values, the two systems and small helpers for async code |

## One action, from Enter to result

1. The launcher collects the input and calls `OperationSpec::accept`, which fills in defaults and refuses what does not fit. Input from a model goes the same way.
2. The handler's `prepare` looks up the exact targets and returns a `ResolvedCall`. It changes nothing.
3. `Operation::check` turns it into a `CheckedCall`, which only this function can make and which everything below takes. It refuses a call that belongs to another operation, or to the same one in another action, and a call that goes beyond its registry entry: another host, an undeclared input, an input that leaves without a word about it, something private that is not listed, a link without a word about where it leads, a change without a target, a destroyed target without a fact, or anything online while the person is still typing. It also refuses a card without words: an empty sentence in `does`, for everything but a person who only looks something up and gets no question, and an empty question, read note or name of a target. The call of an extension's tool has to name that extension with its commit. For a model it also refuses an operation that is not offered to the AI, and a file that only stands for something else and would open. `Operation` joins the entry with its whole name, so the launcher looks it up once and uses it for every step here.
4. The call becomes an `UncheckedCall`, which `execute` asks for. There are three ways to get one:
   - `UncheckedCall::by_person`, for what a person started. `ResolvedCall::needs` says how. One press is enough for Read and Change. A call with a `confirm` question needs a second press after it was shown. Destroy needs a hold of 1.2 seconds after it was shown, and the launcher measures it. A press that began before `operation.shown` arrived is refused.
   - `PendingApproval::answer` and `Approval::redeem`, for what a model asked for. The approval window shows the card and says so with `approval.shown`. The launcher then refuses every answer that began earlier than 0.7 seconds after that. The answer is `Answered::Run` with an `Approval`, `Skipped` or `Stopped`, and an error means that the card is still waiting or was used already. `redeem` opens only the call with the same hash, for the same step, within 5 minutes, once. It also says whether the model may see the result. If the step destroys something, a yes needs the hold too. The card lists the earlier steps that changed or sent something, with how each `ended` and the time at which something of it left, so nothing is called done that failed or that nobody knows about.
   - `UncheckedCall::by_relaxed_read`, for a model's step that only reads, when the person has allowed that for good with the setting `ai.relaxed-reading`. It refuses everything that goes online, asks a question or belongs to an extension, and everything private if the model is not on this computer. A model on another computer at home is not on this one. Its address has a port, such as `192.168.1.20:11434`, and `Destination::is_this_computer` tells the two apart.

   A `Press` is made from the launcher's clock and cannot be copied, so one press or one hold answers one thing. Its first end counts, and a press without an end is never a hold. A `CheckedCall` remembers whom it was checked for, so a call of a person is not one of a model.
5. `Context::to_execute` takes the `UncheckedCall` and makes the context for `execute`.
6. `execute` opens the call with `recheck`, which compares the targets as they are now. `wanted` says what to look up again, without the old facts. If a fact differs, the answer is `Problem::Changed`, "This changed, approve again", and nothing was done. Until `recheck` has succeeded, the call can only look at things.

An operation that only calculates is a plain function passed to `calculate`. The card of a model shows its `ai_description`, so write that for a person too. An action that understands typed text, such as "todo buy milk", adds `typed`. One that has to run when Sneck starts adds `at_start`.

An operation that can be taken back returns an `Undo` with its `Outcome`: the call that does it, and `left`, the targets that the operation left behind, as the methods returned them. The undo is an operation of its own and runs through the same steps. After its `prepare`, the launcher asks `Undo::still_fits`, which answers `Problem::Changed` if any of `left` is gone or differs, so an undo never throws away newer work. `left` is empty only if the undo makes sure of that by itself, as `Files::cut_end` does. What Sneck puts into such a call, or into the call behind a button, has the source `earlier`.

## The guard

A handler gets everything through `Context`: the platform, the clock, chance, saved records, settings and the internet. A guard stands in front of all of it and answers `Blocked` to what the registry entry and the running call do not cover. `action/guard.rs` has one line for each method.

| What a method does | When it is let through |
|---|---|
| Reads something private | The entry has the source in `reads`. While a call runs, the call also has a `ReadNote` for it, so that the card says so. `files` covers `file-names`. |
| Takes over the screen or lets the system ask for a permission (`MayAsk::Yes`) | As for reading, and only after `recheck` and not on a key press |
| Sends a copy command to another app | As for reading, in `prepare` when a person pressed Enter, or after `recheck` |
| Shows or plays something | After `recheck` |
| Changes something | After `recheck`, with risk `change` or `destroy`, and the call has exactly this thing as a target, with the same facts |
| Destroys something | The same with risk `destroy` |
| Sends something | After `recheck`, to a host in `sends`, if `OutboundRequest::stays_with_its_host` agrees with the path and the headers. The client asks that too. |
| Belongs to the launcher | Never |

- **Targets.** The types in `capability` make their own targets, for example `RunningApp::target`, `FileInfo::target` and `Themes::target`. Use those, because the guard compares with them. `AppInfo::target` is for opening an app or opening something with it. A new file is named by its full path, or by the folder it goes into. A file that comes back from the trash is named by its full path, next to its own target. A method that does not say what it acts on, such as `Lock::lock`, needs any target of the kind `computer`, and `Clipboard::write` needs one of the kind `clipboard`.
- **Files that open.** The target of a file or folder that a call opens is marked with `Target::opened`. The guard opens no other, for nobody. `FileManager::reveal` only shows a file and needs no mark.
- **New names.** The target of a file that a call renames has the new name from `Target::renamed`, so the card shows it, and the file gets no other. Two files that swap their names, or a name that only changes its capitals, need a name in between. The guard allows one that `is_moment_name` accepts, such as `sneck-rename-7.txt`. The operation gives every file its real name in the same run, also if a later file fails, and saves both names before, so that `at_start` can finish after a crash.
- **Files that a call made.** While it runs, a call may go on with a file that it created, moved or changed itself. That covers writing to it, renaming it and putting it in the trash. A file that was created under a name in between gets only the name whose full path the call has as a target. It opens or shows such a file only if the call also names its path, and to open it that target has the mark.
- **Paths.** Every method that takes a path refuses one that `is_local_path` refuses, also in `prepare`, because asking is enough to connect to a server. That goes for the files that `Clipboard::write` puts on the clipboard too.
- **What was in front.** `Context::front` has the app and window that were in front when the launcher opened. That is private, so it needs `apps` in `reads`. `Context::launcher_screen` needs nothing.
- **Settings.** `Context::setting` reads one setting and needs `saved` in `reads`. No operation can change a setting.
- **Records.** Deleting, changing or replacing an existing record needs risk `change`, and `destroy` in the clipboard history and the search history, where nothing brings it back. An operation that deletes a record with risk `change` therefore has to offer Undo. The call names the record as `Record::target` does, except in a collection that is only kept while it is useful, such as timers. The journal, the network log, chats and the data of extensions belong to the launcher.
- **Records of an operation that only reads.** Risk `read` may put a download into `Rates` and `Weather` and replace the one before, also for a model. It may add to the search history and to the places for the weather if a person started it. Such a change says that the record is new, with `expected: Some(0)`, so `Records::put` does not do for it.

**Time.** `timeout_ms` is for the work of an operation and never over an hour. An operation can wait for the person to pick something or to answer a question of the system, for the end of a text that is read aloud, or for the computer to wake. The guard measures that time by the methods that were called, and `Context::waited` says how much it is so far. The methods of `Files` and `Trash`, `Appearance::themes`, `Appearance::set_themes` and `Power::end_session` have no `MayAsk`, but macOS can still ask for a permission before it answers them. So their whole time counts as waiting until `Permissions::state` says `allowed` or `denied`. macOS never says that for Files & Folders, so on a Mac the time in methods that need it is never part of the limit, and only the person ends one that hangs. The launcher takes all of this off what has passed before it calls an operation stuck. Nobody writes a day as a limit, and no entry has to say that it waits.

The guard limits mistakes in our own actions and what a model or an extension can talk them into. It goes by what a call names and not by what a handler has in mind, and it cannot hold back code that calls the system without it. In the actions, `crates/actions/clippy.toml` refuses code that goes past the guard, such as opening a file, starting a program, or asking for the time or for chance without the `Context`. It knows only the libraries in its list, so whoever brings a new one into the actions adds what goes past the guard there. During `prepare` the guard lets everything in `reads` through and cannot tell whether the call will say so. Reviews have to look for that.

`crates/contracts/tests/sketches` has actions 10, 18, 27, 33, 41, 62, 71 and 97 written this way, with tests. They show the shape and are not the shipped actions. `bypasses.rs` in the same folder has one test for each way around the approval that was found so far. Two of them show a rule that other code has to keep: `Paste` in `crates/platform` compares the number of the clipboard, and the launcher compares `revision`.

## Links

`LinkKind::of` says what a link leads to, and nothing else in the code decides that.

| Kind | Links | Reach | Who may open it |
|---|---|---|---|
| `web` | `http`, `https` | outside, and its host is in `sends` | everybody |
| `mail` | `mailto` with plain addresses and only the fields `to`, `cc`, `bcc`, `subject` and `body` | outside, because all it carries leaves, although no host is in `sends` | everybody |
| `settings` | `ms-settings` and `x-apple.systempreferences`, with nothing but the name of a page | computer | a person |
| `app` | every other scheme | unseen, and the row says so | a person |
| none | links that run or install something, such as `javascript`, `data`, `file`, `ms-msdt` or `search-ms`, and links that are not written plainly | | nobody |

An operation that opens links has the kinds other than `web` in `opens`, and the call has the whole link as a target of kind `link`. An entry that is offered to the AI cannot have `settings` or `app` there. A quick link of the person's own can be of any kind in the table, so opening one is an operation that is not offered to the AI. The tool that opens a link for a model is another one.

Web and mail links are ASCII only, so that no letter hides or only looks like another one. Whoever makes a link out of something typed percent-encodes everything else before, and writes a host with other letters in its `xn--` form. A link of another app may still have hidden letters in it, so the interface shows those as codes.

A file can stand for something else too, such as a `.url`, `.webloc` or `.lnk` file. Nobody sees where it leads before it opens. `is_link_file` knows them by their endings, and every `FileKind::Link` counts too, because it can lead to one of them. A call that opens one reaches `unseen`, also if its entry says less, so the row of such a file says `unseen` before the person presses Enter. For a model `Operation::check` refuses the call before there is a card, and the sentence says why. What a link in a folder leads to can be opened by its own path. The list is not complete, and a program or a script does what it wants anyway once it is open.

A quick link can have `{text}` where the typed words go. `LinkKind::of_template` checks one before anybody has typed something, for the form and for `offer.quick-link`. It tries a number and a host name in that place, so `http://localhost:{text}` counts as a web link. `LinkKind::of` checks the finished link when it opens.

Which app opens a link is a question for the system too, so the guard refuses it for a link that nobody may open, also in `prepare`.

## Views

A `View` is a flat map of nodes that name their children, and a list of pages, each with its own root. The last page is shown, and Esc goes back to the one under it. Code writes nested `Element` values and turns them into a `View`. `changes_to` finds the difference to the next one, and `apply` checks a whole update before it changes anything. It checks only the pictures that come with the update, so a receiver starts with an empty view.

- A handler is an id. The interface sends back the id, a value and the `revision` of the update that it had drawn, never a call. The reply to `view.used` says how it went.
- Esc names the page that the window showed, as its root. If `View::is_on_top` says no, another page is on top by now, and `view.leave` and `view.back` do nothing.
- A built-in action gets its handler ids from `Screen::on`. The id comes from the call itself, so an event that arrives late cannot start a different one. Each needs a sentence, and the same call has the same one everywhere in a screen. Tests stop if not. `effects` in `view.changed` says how far each handler reaches.
- Rows are told apart by `key`. Node ids of built-in actions follow the position.
- `LoadState` says whether the view is ready, loading, partly there or failed. What is already there stays usable. A `Detail` beside a list has a `loading` of its own. For one that is a whole page its owner sets both, and they agree.
- A view that failed can start again with `view.restart`. The launcher remembers what opened it, also if that was a hotkey, and answers with a new view that has a new id.
- An alert belongs to a view and never stands in for an approval. A toast has its own message, because it can outlive the view. It has a number, so that a change that arrives after the person closed it does not bring it back, and `view.toast-closed` tells the extension.
- `value` of a field is what its owner wants in it. Without one the field keeps what the person typed, starting from `default`. An empty text means no date and no selected item.
- What the person typed stays when an older answer arrives. `ViewUpdate` has the exact rule. `reset` starts one field over in any case. `reset` and `focus` are only for fields that are there after the update.
- An action with `picks_date` asks for a date and gets it as its value. A menu can hold menus, up to `DEEPEST_MENU` inside one another. The runner for extensions puts the entries of a deeper one into the third.
- `Kept` is what the person leaves in a view: the search text, the selected row and the fields. The window hands it over with `view.leave` and `window.clear`, forgets it, and gets it back with `view.opened`.
- A view of a built-in action cannot load a picture from the internet. A view that names a picture on a server by its path, one of another extension, one of its own outside of its folder, or one on the web without a plain `http` or `https` address, is refused as a whole, so the runner for extensions leaves such a picture out before. For every other picture that is not in the window already, the window asks the launcher at an address with `PICTURE_SCHEME`. The launcher answers if `View::shows` knows the picture.
- The file in `preview` of an item is on this computer, or the view is refused as a whole. The runner for extensions leaves any other path out before.
- Three things from the public interface for extensions are left out for good, and the wrapper names them as different: a color that the window must not adjust, because a text always stays readable, the number of items that a list loads at a time, and a name for a preview other than that of its file.
- An `asset` is named from the folder of the extension, so a picture that an extension calls `icon.png` is sent as `assets/icon.png`.
- An extension says with `submitted` in its `view.changed` whether it accepted a form. Its handler can find something wrong, and then the launcher keeps the draft.
- What an extension leaves out stays empty. The runner makes up no title for an `Empty` and no `picture_words` for a grid item, and the window uses its own words.
- A small picture can travel inside the message as `data`, up to `LARGEST_PICTURE`. The window draws it with an image element, also an SVG, and never puts it into its page.
- Markdown names a plain web address as it is, and only with `loads_pictures` it is loaded. Every other picture stands in `pictures` of the `Detail`, and the Markdown says which one with `sneck-picture:/0`. So the address carries nothing to check, and `apply` checks the list like all pictures.
- An exact color is a `ColorCode`, `#RRGGBB` or `#RRGGBBAA`, so nothing else gets into a style.
- A `file-picker` gets its paths from the dialog of the system with `view.pick-files`. The launcher opens it only for a field that `View::file_picker` finds on the page that is shown, and only the window that asked gets the answer. No action and no extension can open one.
- A link in a view opens nothing. The window sends `view.open-link`, and the launcher decides.

## Messages

All channels speak JSON-RPC 2.0. The module comment of `message` has the rules for starting, canceling, late answers and size. Each message names who may send it, and `read` refuses it from anyone else. Only the approval window can send `approval.answer`.

After "Run it, then show me the result" the model waits. The launcher sends `approval.show-result` with exactly what the model would get, and apart from it what stays here in any case. The window says `approval.result-shown`, and `approval.answer-result` sends the result on or keeps it. The window shows one thing at a time, so a card and a result take each other's place. The launcher shows what was covered again, and then the 0.7 seconds in which nothing counts begin again too, because the window says once more that it is there.

Search results and the reply to Enter follow two numbers. `generation` counts what the person typed, and `revision` counts the results for it. `operation.start-item` names both. If the call reaches farther than the row said, the launcher does not run it. After the launcher was hidden, `strip.show` says how something went.

An extension writes there with `window.say`, with up to two buttons. For each message with buttons it hears once that the message is gone, and whether the person pressed one. Once its view has closed, a process ends when no toast and no message with buttons is left.

The launcher starts each extension process in a process group of its own on macOS, and in a job object of its own on Windows that ends everything in it when it closes. When the process has ended, for whatever reason, the launcher ends the whole group or job. So a program that an extension started ends with the command, also one that is meant to go on, such as one that keeps the computer awake. No message names such programs, and the documentation for extensions says that they end. On macOS a program can leave its group, for example one that Node starts with `detached`. Nothing here finds that one.

`app.run` is the launcher's own menu. `LauncherCommand` is its whole list: open the settings, check for an update, and quit. The tray icon and the menu bar icon get the same list. These are no actions, so they are not in the catalog, and no action, extension or model can ask for one. Only the main window and the settings window send it, and the words of their menus are their own. A check for an update goes online, so the window marks it as leaving, and it installs nothing.

With `offer.quick-link` and `offer.snippet` an extension fills in the launcher's own form for a new one. The form names the extension, and only the person saves it.

`command.launch` runs only what Sneck has. For a command in the menu bar it runs nothing and answers `Unsupported`, whether the person or a schedule wants it.

The builder never compiles Swift or Rust. The launcher names such parts in `prebuilt`, each with the SHA-256 it has to have. A tool with a question of its own says `asks` in the report, and its words are not shown, because the approval card asks before every tool.

| Channel | Limit | Between |
|---|---|---|
| Interface | 16 MiB | the launcher and its windows |
| Extension | 16 MiB | the launcher and one extension process |
| Builder | 4 MiB | the launcher and the process that builds an extension |

## Conventions

- Fields have the same `snake_case` name in Rust, JSON, TOML and TypeScript. The values of enums use `kebab-case`.
- A field that can be empty is written as `null` and may be left out when it is read.
- Whole numbers stay below 2^53, because JavaScript cannot hold more. Inputs, results and facts have no fractions. An exact decimal is text.
- Positions in text count UTF-16 units, as JavaScript does. Make them with `TextRange::from_bytes`.
- How the person writes numbers, dates, money and measures is in `Region::details`, which needs nothing in the catalog. An action asks it each time and never guesses from a language or a time zone. The times that a window writes itself follow `clock_24` in `Look`.
- A window gets its `Look` from `Look::for_windows`. That is the only place that decides about glass, from the system, the setting `window.glass`, "Reduce transparency" and "Increase contrast". The launcher sends `window.look-changed` when one of them changes, and a window draws what it is told.
- A name that ends in `_at` is a `Timestamp`, in milliseconds since 1970. It is for showing and storing. To measure how much time has passed, use `Moment`, which nobody can set and which goes on while the computer sleeps.
- A place on the internet or at home is a `Destination`: a host, and the port if it is not the usual one. The network log uses it too. A `HostName` has neither a port nor a number for an address, and is for what our own actions call.
- A path from anywhere else goes through `is_local_path`, and an app through `AppId`, before anybody asks the system about it. Asking is enough to make Windows sign in to a server. The guard holds operations to it, and code without a guard asks for itself.
- What Sneck keeps for an extension is in `ExtensionId::folder`, not in a folder with the bare id, because two ids can differ in capitals only.
- Whatever has to stay the same between `prepare` and `execute` is a `fact` of its target. `show` is only for reading. `FileInfo::target` and `TrashSummary::target` do this for files and for the trash.
- An error that may have changed something says so with `may_have_happened`. Look before trying again.

## How to add something

Every list below has one line for each entry, so nobody has to change a line that somebody else needs. If git still reports a conflict because two branches added in the same place, keep both lines.

**An action.** Add a table to `crates/actions/catalog.toml`, and a file in `crates/actions/src` with a function that returns its `ActionHandlers`. `enter` is the word on the bar and `icon` the Lucide icon in front of the title. The search shows both, and nothing makes them up. The test of a ready operation sits in that same file, and its name begins with the id of the operation in snake case, such as `hash_file_reads_in_pieces` for `hash-file`. Without one the operation stays `planned`. `reads` is for what the code asks for itself. A selection or a copied text that only fills a field for the person is in `fill_from` and not in `reads`, because `reads` makes every step of a cloud model ask. Tests call `ActionSpec::faults` and `ActionHandlers::faults`, which name every mistake. No file here changes.

**A method of a capability.** Add it to the trait in `capability/<name>.rs` with a body that answers `unsupported_later()`. Add its line in `action/guard.rs`, which says what a call needs to use it. Then add it for each system in `crates/platform`. The lint `clippy::missing_trait_methods` fails for a method without a line in the guard and lists what a system still lacks.

**A capability.** Add `capability/<name>.rs`. In `capability/mod.rs` add the module, its names, a method in `Platform` and a line for `Missing`. Add a block in `action/guard.rs`.

**A message.** Add a struct to the file of its area, for example `message/interface/search.rs`. Implement `Message`, and `Request` if it gets a reply, and add a line to `METHODS` in the same file. A new area is a new file and one line in the `mod.rs` beside it. Add a sample in `tests/wire/samples`. A test fails if one is missing.

**A node.** Add a struct in `view`, a variant of `Part` with the parents it may have in `may_hold`, and a sample. An exhaustive `switch` over `kind` in the interface then stops compiling until it handles the new one.

**A setting.** Add a constant and its line in `ALL` in `settings/known.rs`. Settings that differ between computers, such as hotkeys and paths, use `ThisComputer`. Add its key and its file to the list in `tests/rules/settings.rs` too.

**A kind of record.** Add a variant to `Collection` and to `ALL`, and say in `rules` how long it stays and whether it may sync. A test checks that history never syncs.

**A design token.** Add its name to its group in `tokens.rs` and its values to the interface's CSS.

## TypeScript

`packages/contracts/src/index.ts` is written from the Rust types, and `samples.ts` holds one example of every message as serde writes it. Import them as `@sneck/contracts` and `@sneck/contracts/samples`. A test fails if either file is stale, and `tsc` checks the samples against the types. After any change to a type or a comment here, and after a merge conflict in one of these files, write them again:

```
SNECK_WRITE=1 scripts/with-compile-lock.sh cargo test -p sneck-contracts --test wire
```

## What makes a change breaking

- **Messages.** A new message or a new optional field is safe. Anything that an older build would misread needs a higher `PROTOCOL`. The launcher and its child processes ship together, so this only catches a mixed installation.
- **The hash.** A test holds the known hash of one call. If a change to `ResolvedCall` moves it, raise the number in the purpose text in `approval.rs`.
- **Saved entries.** The stamp of an alias, a quick link or a snippet has a hash of the entry as it stands in the file, without fields at their default. So a new field needs a default, and a default never changes. If a person adds a field by hand that an older version does not know yet, with just its later default, the entry gets a new stamp once after the update. A test holds the known hash of one entry.
- **The database.** Add an `Upgrade` with the next number. Never edit an old one. Make a backup first, and run all upgrades in one transaction. A database from a newer version is refused and left alone.
- **Settings files.** Unknown keys, unknown values and values of the wrong type stay in the file, dates included. A date without quotation marks where an entry has a text becomes that text. Unknown keys in a `stamp` are dropped, so a stamp gets no new ones in version 1. A file from a newer version is read and never written. Comments are lost when Sneck changes a file.

## Not here yet

These only add to what is here and come with the milestones that need them:

- Work that becomes due while Sneck runs: timers, reminders, work sessions and whatever else actions 51 to 54 wait for. `at_start` runs once and only finishes what a crash or a quit left half done, and `Power::watch` and `Notifications::watch` belong to the launcher. If your action needs this, stop and ask instead of building a way around it.
- For extensions: the words a tool asks with before it runs, `AI.ask`, sign-in, menu bar commands, moving windows, and pasting while the launcher stays open. Until then the wrapper for extensions has to say plainly that these are not supported.
- The preview of a file, a dialog that saves a file, and Apple's own color picker.
- The question whether to install an update that was found. `app.run` only says that there is one.
- A type for the entries of the journal. It comes with the settings window that shows them.
- Sync itself. The formats already hold what it needs.
